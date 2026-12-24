//! Lo que se sabe del programa mientras se lee, y cómo se lee.

use crate::arena::{Arena, Full, Text};
use crate::ast::{Body, Node, NodeId, NodeKind};
use crate::error::{Error, Failure};
use crate::generator::Generator;
use crate::image::{Image, Summary};
use crate::lexer::{Kind, Lexer, Symbol, Token, Word};
use crate::library;
use crate::types::{TypeId, Types};

pub(crate) type Outcome<'a, T> = Result<T, Failure<'a>>;

/// Lo más que se mete una cosa dentro de otra. Leerlas gasta pila, y la de la máquina es corta.
const MAX_DEPTH: usize = 40;
/// Un registro por argumento: no se pasan por la pila.
pub(crate) const MAX_ARGUMENTS: usize = 8;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Meaning {
    Type,
    /// Una variable de la función.
    Local(u16),
    /// Dónde está.
    Global(i64),
    Function(u16),
    Constant(i64),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Name<'a> {
    pub text: Text<'a>,
    pub meaning: Meaning,
    pub of: TypeId,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Function<'a> {
    pub name: Text<'a>,
    pub returns: TypeId,
    /// Desde dónde y cuántos, en `parameters`.
    pub first_parameter: u16,
    pub parameters: u8,
    pub is_variadic: bool,
    /// En qué instrucción empieza.
    pub start: Option<u32>,
    /// Dónde se usa por primera vez.
    pub used: Option<u32>,
    /// Es otra que se llama igual.
    pub same_as: Option<u16>,
}

/// Todo lo que hace falta para compilar un programa. Es grande: su sitio es la memoria estática.
pub struct Compiler<'a> {
    pub(crate) lexer: Lexer<'a>,
    pub(crate) token: Token<'a>,
    pub(crate) next: Token<'a>,
    /// Lo que se está compilando es la biblioteca.
    pub(crate) in_library: bool,
    /// Cuántas funciones son suyas. Van las primeras.
    library_functions: usize,
    depth: usize,

    pub(crate) types: Types<'a>,
    pub(crate) names: Arena<Name<'a>, 1024>,
    /// Desde dónde no se puede repetir un nombre.
    pub(crate) scope: usize,
    pub(crate) functions: Arena<Function<'a>, 384>,
    pub(crate) parameters: Arena<TypeId, 1024>,

    pub(crate) body: Body,
    pub(crate) returns: TypeId,
    pub(crate) loops: usize,
    /// Dónde se puede hacer `break`: también en un `switch`.
    pub(crate) breakable: usize,
    pub(crate) switch: Option<u16>,
    pub(crate) switches: u16,

    pub(crate) generator: Generator,
    pub(crate) image: Image,
}

const NO_TOKEN: Token<'static> = Token {
    kind: Kind::Nothing,
    position: 0,
};

impl Default for Compiler<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Compiler<'a> {
    /// Todo ceros, para que quien lo tenga en memoria estática no lo lleve en su ejecutable.
    pub const fn new() -> Compiler<'a> {
        Compiler {
            lexer: Lexer::EMPTY,
            token: NO_TOKEN,
            next: NO_TOKEN,
            in_library: false,
            library_functions: 0,
            depth: 0,
            types: Types::new(),
            names: Arena::new(Name {
                text: Text::NONE,
                meaning: Meaning::Type,
                of: TypeId::VOID,
            }),
            scope: 0,
            functions: Arena::new(Function {
                name: Text::NONE,
                returns: TypeId::VOID,
                first_parameter: 0,
                parameters: 0,
                is_variadic: false,
                start: None,
                used: None,
                same_as: None,
            }),
            parameters: Arena::new(TypeId::VOID),
            body: Body::new(),
            returns: TypeId::VOID,
            loops: 0,
            breakable: 0,
            switch: None,
            switches: 0,
            generator: Generator::new(),
            image: Image::new(),
        }
    }

    /// Compila un programa. Si sale bien, `write` da el ejecutable.
    pub fn compile(&mut self, source: &'a str) -> Result<Summary, Error<'a>> {
        self.image.clear();
        self.names.clear();
        self.functions.clear();
        self.parameters.clear();
        self.scope = 0;
        self.depth = 0;
        let started = self.types.start().map_err(|_| Failure::new(0, FULL));
        started
            .and_then(|()| self.read(library::HEADER, true))
            // La biblioteca está probada: si falla ella, es que no ha quedado sitio.
            .and_then(|()| {
                self.scope = self.names.len();
                self.library_functions = self.functions.len();
                self.read(source, false)
            })
            .map_err(|failure| failure.locate(source))?;
        let library_names = self.scope;
        self.connect().map_err(|failure| failure.locate(source))?;
        // La biblioteca no ve los nombres del programa.
        self.names.truncate(library_names);
        self.scope = 0;
        self.read(library::SOURCE, true)
            .and_then(|()| {
                let functions = &self.functions;
                self.image.connect_calls(functions)
            })
            .map_err(|failure| {
                Failure {
                    position: 0,
                    ..failure
                }
                .locate(source)
            })?;
        Ok(self.image.summary())
    }

    /// Da el ejecutable a trozos, en orden. Lleva dentro el texto, para poder seguirlo.
    pub fn write<E>(
        &self,
        source: &str,
        sink: impl FnMut(&[u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        let start = self
            .functions
            .iter()
            .find(|function| function.name == *library::START);
        let start = start.and_then(|function| function.start).unwrap_or(0);
        self.image.write(start, source, sink)
    }

    fn read(&mut self, source: &'a str, in_library: bool) -> Outcome<'a, ()> {
        self.in_library = in_library;
        self.lexer = Lexer::new(source);
        self.next = self.lexer.next()?;
        self.advance()?;
        while self.token.kind != Kind::End {
            self.external_declaration()?;
        }
        Ok(())
    }

    /// Une el programa con la biblioteca: `main` la llama ella, y lo que el programa declara sin
    /// definir puede ser suyo.
    fn connect(&mut self) -> Outcome<'a, ()> {
        let library = self.library_functions;
        let find = |functions: &[Function<'a>], name: &str| {
            let position = functions.iter().position(|each| each.name == *name);
            position.map(|position| position as u16)
        };
        let (ours, theirs) = self.functions.split_at_mut(library);
        let main = find(theirs, "main").filter(|main| theirs[usize::from(*main)].start.is_some());
        let Some(main) = main else {
            return Err(Failure::new(0, "there is no main function"));
        };
        if let Some(needed) = find(ours, "main") {
            ours[usize::from(needed)].same_as = Some(main + library as u16);
        }
        for function in theirs {
            let (None, Some(used)) = (function.start, function.used) else {
                continue;
            };
            let known = find(ours, function.name.get())
                .filter(|known| ours[usize::from(*known)].parameters == function.parameters);
            let Some(known) = known else {
                let text = "this function is never written:";
                return Err(Failure::about(used, text, function.name.get()));
            };
            function.same_as = Some(known);
            ours[usize::from(known)].used = Some(used);
        }
        Ok(())
    }

    pub(crate) fn advance(&mut self) -> Outcome<'a, Token<'a>> {
        let token = self.token;
        self.token = self.next;
        self.next = self.lexer.next()?;
        Ok(token)
    }

    pub(crate) fn position(&self) -> u32 {
        self.token.position
    }

    pub(crate) fn fail<T>(&self, text: &'static str) -> Outcome<'a, T> {
        Err(Failure::new(self.position(), text))
    }

    pub(crate) fn is(&self, symbol: Symbol) -> bool {
        self.token.kind == Kind::Symbol(symbol)
    }

    /// Avanza si viene eso.
    pub(crate) fn accept(&mut self, symbol: Symbol) -> Outcome<'a, bool> {
        let found = self.is(symbol);
        if found {
            self.advance()?;
        }
        Ok(found)
    }

    pub(crate) fn accept_word(&mut self, word: Word) -> Outcome<'a, bool> {
        let found = self.token.kind == Kind::Word(word);
        if found {
            self.advance()?;
        }
        Ok(found)
    }

    /// `text` es lo que se dice si no está.
    pub(crate) fn expect(&mut self, symbol: Symbol, text: &'static str) -> Outcome<'a, ()> {
        if self.accept(symbol)? {
            Ok(())
        } else {
            self.fail(text)
        }
    }

    pub(crate) fn semicolon(&mut self) -> Outcome<'a, ()> {
        self.expect(Symbol::Semicolon, "a ; is missing before this")
    }

    pub(crate) fn name(&mut self) -> Outcome<'a, &'a str> {
        match self.token.kind {
            Kind::Name(name) => {
                self.advance()?;
                Ok(name)
            }
            Kind::Word(_) => self.fail("this word cannot be a name"),
            _ => self.fail("a name goes here"),
        }
    }

    /// Lo que hay dentro de algo, sin pasarse de hondo.
    pub(crate) fn nested<T>(
        &mut self,
        inside: impl FnOnce(&mut Self) -> Outcome<'a, T>,
    ) -> Outcome<'a, T> {
        if self.depth == MAX_DEPTH {
            return self.fail("too many things inside each other");
        }
        self.depth += 1;
        let result = inside(self);
        self.depth -= 1;
        result
    }

    pub(crate) fn room<T>(&self, result: Result<T, Full>) -> Outcome<'a, T> {
        result.map_err(|_| Failure::new(self.position(), FULL))
    }

    pub(crate) fn find_name(&self, text: &str) -> Option<Name<'a>> {
        self.names
            .iter()
            .rev()
            .find(|name| name.text == *text)
            .copied()
    }

    pub(crate) fn declare(
        &mut self,
        position: u32,
        text: &'a str,
        meaning: Meaning,
        of: TypeId,
    ) -> Outcome<'a, ()> {
        if self.names[self.scope..]
            .iter()
            .any(|name| name.text == *text)
        {
            return Err(Failure::about(
                position,
                "there is already something called",
                text,
            ));
        }
        let pushed = self.names.push(Name {
            text: Text::new(text),
            meaning,
            of,
        });
        self.room(pushed).map(drop)
    }

    /// Lo que se declare dentro se olvida al salir.
    pub(crate) fn scoped<T>(
        &mut self,
        inside: impl FnOnce(&mut Self) -> Outcome<'a, T>,
    ) -> Outcome<'a, T> {
        let outer = self.scope;
        self.scope = self.names.len();
        let result = inside(self);
        self.names.truncate(self.scope);
        self.scope = outer;
        result
    }

    pub(crate) fn node(
        &mut self,
        position: u32,
        kind: NodeKind,
        of: TypeId,
    ) -> Outcome<'a, NodeId> {
        let below = match kind {
            NodeKind::Deref(a)
            | NodeKind::Convert(a)
            | NodeKind::Expression(a)
            | NodeKind::SystemCall(a)
            | NodeKind::Call(_, a)
            | NodeKind::Return(a) => self.height(a),
            NodeKind::Binary(_, a, b)
            | NodeKind::And(a, b)
            | NodeKind::Or(a, b)
            | NodeKind::Comma(a, b)
            | NodeKind::Assign(a, b)
            | NodeKind::Update(a, b)
            | NodeKind::UpdateAfter(a, b)
            | NodeKind::Before(a, b)
            | NodeKind::LoopOnce(a, b)
            | NodeKind::Switch(a, b, _) => self.height(a).max(self.height(b)),
            NodeKind::Conditional(a, b, c) | NodeKind::Loop(a, b, c) => {
                self.height(a).max(self.height(b)).max(self.height(c))
            }
            // El resto de estas se recorre en un bucle: ver `Chain`.
            NodeKind::If(a, b, _) => self.height(a).max(self.height(b)),
            NodeKind::Argument(a, _) | NodeKind::Sequence(a, _) => self.height(a),
            _ => 0,
        };
        if below >= MAX_HEIGHT {
            return Err(Failure::new(
                position,
                "this is too long: split it in several steps",
            ));
        }
        let pushed = self.body.nodes.push(Node {
            kind,
            of,
            position,
            height: below + 1,
        });
        let text = "this function is too long: split it in several";
        pushed
            .map(Body::id)
            .map_err(|_| Failure::new(position, text))
    }

    fn height(&self, id: NodeId) -> u8 {
        self.body.get(id).height
    }

    /// Pone un nodo detrás del último de la cadena.
    pub(crate) fn link(&mut self, chain: &mut Chain, node: NodeId) {
        if chain.first == NodeId::NOTHING {
            *chain = Chain {
                first: node,
                last: node,
            };
            return;
        }
        let kind = match self.body.get(chain.last).kind {
            NodeKind::Sequence(item, _) => NodeKind::Sequence(item, node),
            NodeKind::Argument(value, _) => NodeKind::Argument(value, node),
            NodeKind::If(condition, yes, _) => NodeKind::If(condition, yes, node),
            kind => kind,
        };
        self.body.replace(chain.last, kind);
        // La altura de la cadena la dice el primero.
        let height = self.height(node);
        self.body.raise(chain.first, height);
        chain.last = node;
    }

    pub(crate) fn add_statement(
        &mut self,
        chain: &mut Chain,
        statement: NodeId,
    ) -> Outcome<'a, ()> {
        if statement != NodeId::NOTHING {
            let kind = NodeKind::Sequence(statement, NodeId::NOTHING);
            let node = self.node(self.position(), kind, TypeId::VOID)?;
            self.link(chain, node);
        }
        Ok(())
    }
}

/// Nodos uno detrás de otro: las sentencias de un bloque, los argumentos o los `else if`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chain {
    pub first: NodeId,
    last: NodeId,
}

impl Chain {
    pub const EMPTY: Chain = Chain {
        first: NodeId::NOTHING,
        last: NodeId::NOTHING,
    };
}

const FULL: &str = "the program is too big for this compiler";
const MAX_HEIGHT: u8 = 64;
