//! Tipos, variables y funciones.

use crate::arena::Text;
use crate::ast::{NodeId, NodeKind, Variable};
use crate::error::Failure;
use crate::lexer::{Kind, Letters, Symbol, Word};
use crate::library;
use crate::parser::{Chain, Compiler, Function, MAX_ARGUMENTS, Meaning, Outcome};
use crate::types::{Field, Integer, Struct, Type, TypeId};

const MAX_SIZE: u64 = 16 << 20;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Specifiers {
    of: TypeId,
    is_typedef: bool,
    is_static: bool,
    is_extern: bool,
}

#[derive(Clone, Copy, Debug)]
struct Declared<'a> {
    of: TypeId,
    name: &'a str,
    position: u32,
}

/// Dónde se deja un valor inicial.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// En los datos del programa, desde su principio.
    Data(u32),
    Local(u16, u32),
}

impl Place {
    fn after(self, distance: u64) -> Place {
        let distance = distance as u32;
        match self {
            Place::Data(offset) => Place::Data(offset + distance),
            Place::Local(variable, offset) => Place::Local(variable, offset + distance),
        }
    }
}

impl<'a> Compiler<'a> {
    pub(crate) fn external_declaration(&mut self) -> Outcome<'a, ()> {
        self.start_body()?;
        if self.token.kind == Kind::Define {
            return self.define();
        }
        if self.accept(Symbol::Semicolon)? {
            return Ok(());
        }
        if !self.starts_type() {
            return match self.token.kind {
                Kind::Name(name) => Err(Failure::about(
                    self.position(),
                    "there is no type called",
                    name,
                )),
                _ => self.fail("a declaration goes here"),
            };
        }
        let specifiers = self.specifiers()?;
        if self.accept(Symbol::Semicolon)? {
            return Ok(());
        }
        let first = self.declarator(specifiers.of)?;
        if self.is(Symbol::OpenParen) && !specifiers.is_typedef {
            return self.function(first);
        }
        let mut declared = first;
        loop {
            self.variable(specifiers, declared)?;
            if !self.accept(Symbol::Comma)? {
                return self.semicolon();
            }
            declared = self.declarator(specifiers.of)?;
        }
    }

    fn define(&mut self) -> Outcome<'a, ()> {
        self.advance()?;
        let position = self.position();
        let name = self.name()?;
        if self.is(Symbol::OpenParen) && self.position() == position + name.len() as u32 {
            return self.fail("#define can only give a name to a number");
        }
        if self.token.kind == Kind::EndOfLine {
            return self.fail("#define needs a number here");
        }
        let (value, of) = self.constant()?;
        if self.token.kind != Kind::EndOfLine {
            return self.fail("#define can only give a name to a number");
        }
        self.advance()?;
        self.declare(position, name, Meaning::Constant(value), of)
    }

    pub(crate) fn starts_type(&self) -> bool {
        match self.token.kind {
            Kind::Word(word) => matches!(
                word,
                Word::Char
                    | Word::Const
                    | Word::Enum
                    | Word::Extern
                    | Word::Int
                    | Word::Long
                    | Word::Short
                    | Word::Signed
                    | Word::Static
                    | Word::Struct
                    | Word::Typedef
                    | Word::Unsigned
                    | Word::Void
                    | Word::Double
                    | Word::Float
                    | Word::Union
                    | Word::Register
                    | Word::Volatile
                    | Word::Auto
                    | Word::Inline
            ),
            Kind::Name(name) => self.is_type_name(name),
            _ => false,
        }
    }

    fn is_type_name(&self, name: &str) -> bool {
        let known = self.find_name(name);
        known.is_some_and(|name| matches!(name.meaning, Meaning::Type))
    }

    fn specifiers(&mut self) -> Outcome<'a, Specifiers> {
        let start = self.position();
        let (mut is_typedef, mut is_static, mut is_extern) = (false, false, false);
        let (mut longs, mut shorts, mut chars, mut ints) = (0, 0, 0, 0);
        let (mut signed, mut unsigned) = (0, 0);
        let mut whole = None;
        loop {
            let has_type = whole.is_some() || longs + shorts + chars + ints + signed + unsigned > 0;
            let word = match self.token.kind {
                Kind::Word(word) => word,
                Kind::Name(name) if !has_type && self.is_type_name(name) => {
                    whole = self.find_name(name).map(|name| name.of);
                    self.advance()?;
                    continue;
                }
                _ => break,
            };
            match word {
                Word::Typedef => is_typedef = true,
                Word::Static => is_static = true,
                Word::Extern => is_extern = true,
                // No se vigila, pero se entiende.
                Word::Const => {}
                Word::Long => longs += 1,
                Word::Short => shorts += 1,
                Word::Char => chars += 1,
                Word::Int => ints += 1,
                Word::Signed => signed += 1,
                Word::Unsigned => unsigned += 1,
                Word::Void | Word::Struct | Word::Enum if has_type => {
                    return self.fail("this is already two types");
                }
                Word::Void => whole = Some(TypeId::VOID),
                Word::Struct => {
                    self.advance()?;
                    whole = Some(self.structure()?);
                    continue;
                }
                Word::Enum => {
                    self.advance()?;
                    self.enumeration()?;
                    whole = Some(TypeId::INT);
                    continue;
                }
                Word::Double | Word::Float => {
                    return self.fail("there are no numbers with decimals");
                }
                Word::Union => return self.fail("there are no unions"),
                Word::Auto | Word::Inline | Word::Register | Word::Restrict | Word::Volatile => {
                    return self.fail("this compiler does not know this word");
                }
                _ => break,
            }
            self.advance()?;
        }
        let of = match (whole, longs, shorts, chars, ints, signed, unsigned) {
            (Some(of), 0, 0, 0, 0, 0, 0) => of,
            (None, 0, 0, 1, 0, 0, _) if unsigned < 2 => TypeId::CHAR,
            (None, 0, 0, 1, 0, 1, 0) => TypeId::SIGNED_CHAR,
            (None, 0, 1, 0, 0..=1, 0..=1, 0) => TypeId::SHORT,
            (None, 0, 1, 0, 0..=1, 0, 1) => TypeId::UNSIGNED_SHORT,
            (None, 0, 0, 0, 0..=1, 0..=1, 0) if ints + signed > 0 => TypeId::INT,
            (None, 0, 0, 0, 0..=1, 0, 1) => TypeId::UNSIGNED,
            (None, 1..=2, 0, 0, 0..=1, 0..=1, 0) => TypeId::LONG,
            (None, 1..=2, 0, 0, 0..=1, 0, 1) => TypeId::UNSIGNED_LONG,
            _ => return Err(Failure::new(start, "this is not a type")),
        };
        if u8::from(is_typedef) + u8::from(is_static) + u8::from(is_extern) > 1 {
            return Err(Failure::new(start, "this is not a type"));
        }
        Ok(Specifiers {
            of,
            is_typedef,
            is_static,
            is_extern,
        })
    }

    fn structure(&mut self) -> Outcome<'a, TypeId> {
        let position = self.position();
        let name = match self.token.kind {
            Kind::Name(_) => Some(self.name()?),
            _ => None,
        };
        let known = name.and_then(|name| {
            let mut structs = self.types.structs.iter();
            structs.position(|each| each.name == Some(name))
        });
        let index = match known {
            Some(index) => index,
            None => {
                if name.is_none() && !self.is(Symbol::OpenBrace) {
                    return self.fail("a name or a { goes here");
                }
                let pushed = self.types.structs.push(Struct {
                    name,
                    size: 0,
                    align: 1,
                    is_complete: false,
                });
                self.room(pushed)?
            }
        };
        let found = self.types.find(Type::Struct(index as u16));
        let of = self.room(found)?;
        if self.accept(Symbol::OpenBrace)? {
            if self.types.structs[index].is_complete {
                return Err(Failure::new(position, "this struct is already written"));
            }
            self.nested(|this| this.fields(index as u16))?;
        }
        Ok(of)
    }

    fn fields(&mut self, owner: u16) -> Outcome<'a, ()> {
        let (mut size, mut align) = (0u64, 1);
        while !self.accept(Symbol::CloseBrace)? {
            if !self.starts_type() {
                return self.fail("a field or a } goes here");
            }
            let specifiers = self.specifiers()?;
            loop {
                let field = self.declarator(specifiers.of)?;
                self.check_complete(field.of, field.position)?;
                if self.types.field(owner, field.name).is_some() {
                    let text = "there is already a field called";
                    return Err(Failure::about(field.position, text, field.name));
                }
                let its_align = self.types.align(field.of);
                let offset = size.next_multiple_of(its_align);
                size = offset + self.types.size(field.of);
                align = its_align.max(align);
                if size > MAX_SIZE {
                    return Err(Failure::new(field.position, "this is too big"));
                }
                let pushed = self.types.fields.push(Field {
                    owner,
                    name: Text::new(field.name),
                    kind: field.of,
                    offset: offset as u32,
                });
                self.room(pushed)?;
                if !self.accept(Symbol::Comma)? {
                    break;
                }
            }
            self.semicolon()?;
        }
        if size == 0 {
            return self.fail("a struct needs at least one field");
        }
        let place = &mut self.types.structs[usize::from(owner)];
        place.size = size.next_multiple_of(align) as u32;
        place.align = align as u32;
        place.is_complete = true;
        Ok(())
    }

    fn enumeration(&mut self) -> Outcome<'a, ()> {
        let has_name = matches!(self.token.kind, Kind::Name(_));
        if has_name {
            self.advance()?;
        }
        if !self.is(Symbol::OpenBrace) && has_name {
            return Ok(());
        }
        self.expect(Symbol::OpenBrace, "a name or a { goes here")?;
        let mut value = 0;
        loop {
            let position = self.position();
            let name = self.name()?;
            if self.accept(Symbol::Assign)? {
                value = self.constant()?.0;
            }
            if i64::from(value as i32) != value {
                return Err(Failure::new(position, "this value does not fit in an int"));
            }
            self.declare(position, name, Meaning::Constant(value), TypeId::INT)?;
            value += 1;
            let more = self.accept(Symbol::Comma)?;
            if self.accept(Symbol::CloseBrace)? {
                return Ok(());
            }
            if !more {
                return self.fail("a , or a } is missing before this");
            }
        }
    }

    /// Los asteriscos, el nombre y los corchetes.
    fn declarator(&mut self, base: TypeId) -> Outcome<'a, Declared<'a>> {
        let base = self.stars(base)?;
        if self.is(Symbol::OpenParen) {
            return self.fail("pointers to functions and to arrays cannot be declared");
        }
        let position = self.position();
        let name = self.name()?;
        let of = self.brackets(base, true)?;
        Ok(Declared { of, name, position })
    }

    fn stars(&mut self, mut of: TypeId) -> Outcome<'a, TypeId> {
        while self.accept(Symbol::Star)? {
            let found = self.types.pointer_to(of);
            of = self.room(found)?;
            while self.accept_word(Word::Const)? {}
        }
        Ok(of)
    }

    /// Sin número, la primera medida queda en cero: la dirá el valor inicial.
    fn brackets(&mut self, item: TypeId, is_first: bool) -> Outcome<'a, TypeId> {
        let position = self.position();
        if !self.accept(Symbol::OpenBracket)? {
            return Ok(item);
        }
        let count = if is_first && self.is(Symbol::CloseBracket) {
            0
        } else {
            let (count, _) = self.constant()?;
            if count <= 0 || count as u64 > MAX_SIZE {
                return Err(Failure::new(position, "an array cannot have this size"));
            }
            count as u32
        };
        self.expect(Symbol::CloseBracket, "a ] is missing before this")?;
        let item = self.nested(|this| this.brackets(item, false))?;
        self.check_complete(item, position)?;
        if self.types.size(item) * u64::from(count) > MAX_SIZE {
            return Err(Failure::new(position, "this is too big"));
        }
        let found = self.types.find(Type::Array(item, count));
        self.room(found)
    }

    /// Un tipo suelto, el de `sizeof` o el de una conversión.
    pub(crate) fn type_name(&mut self) -> Outcome<'a, TypeId> {
        let position = self.position();
        let specifiers = self.specifiers()?;
        if specifiers.is_typedef || specifiers.is_static || specifiers.is_extern {
            return Err(Failure::new(position, "this is not a type"));
        }
        let of = self.stars(specifiers.of)?;
        self.brackets(of, false)
    }

    fn check_complete(&self, of: TypeId, position: u32) -> Outcome<'a, ()> {
        let text = match self.types.get(of) {
            Type::Void => "nothing can be of type void",
            Type::Struct(index) if !self.types.structs[usize::from(index)].is_complete => {
                "this struct is not written yet"
            }
            Type::Array(_, 0) => "this array needs a size",
            _ => return Ok(()),
        };
        Err(Failure::new(position, text))
    }

    /// Una variable que está siempre, o el nombre de un tipo.
    fn variable(&mut self, specifiers: Specifiers, declared: Declared<'a>) -> Outcome<'a, ()> {
        let Declared { of, name, position } = declared;
        if specifiers.is_typedef {
            return self.declare(position, name, Meaning::Type, of);
        }
        if specifiers.is_extern {
            let text = "there is only one file, so there is nothing extern";
            return Err(Failure::new(position, text));
        }
        if !self.accept(Symbol::Assign)? {
            self.check_complete(of, position)?;
            let (size, align) = (self.types.size(of), self.types.align(of));
            let reserved = self.image.reserve(size, align);
            let address = self.room(reserved)?;
            return self.declare(position, name, Meaning::Global(address), of);
        }
        if self.types.get(of) == Type::Void {
            return Err(Failure::new(position, "nothing can be of type void"));
        }
        let aligned = self.image.align_data(self.types.align(of));
        let start = self.room(aligned)?;
        let mut nothing = Chain::EMPTY;
        let count = self.initial(Place::Data(start), of, &mut nothing)?;
        let of = self.with_count(of, count)?;
        let filled = self
            .image
            .fill_data(start as usize + self.types.size(of) as usize);
        self.room(filled)?;
        let address = self.image.data_address(start);
        self.declare(position, name, Meaning::Global(address), of)
    }

    /// Un array sin medida toma la de su valor inicial.
    fn with_count(&mut self, of: TypeId, count: u32) -> Outcome<'a, TypeId> {
        match self.types.get(of) {
            Type::Array(item, 0) => {
                let found = self.types.find(Type::Array(item, count));
                self.room(found)
            }
            _ => Ok(of),
        }
    }

    /// Deja un valor inicial en su sitio. En una variable local, son asignaciones que se añaden a
    /// `chain`. Devuelve cuántos elementos tenía, si era un array.
    fn initial(&mut self, place: Place, of: TypeId, chain: &mut Chain) -> Outcome<'a, u32> {
        self.nested(|this| match this.types.get(of) {
            Type::Array(item, count) => this.initial_array(place, item, count, chain),
            Type::Struct(_)
                if !this.is(Symbol::OpenBrace)
                    && let Place::Local(variable, offset) = place =>
            {
                let position = this.position();
                let value = this.assignment()?;
                let target = this.part(position, variable, offset, of)?;
                let copy = this.copy(position, target, value)?;
                let node = this.node(position, NodeKind::Expression(copy), TypeId::VOID)?;
                this.add_statement(chain, node)?;
                Ok(0)
            }
            Type::Struct(owner) => {
                this.expect(
                    Symbol::OpenBrace,
                    "the values of a struct go between { and }",
                )?;
                let mut position = 0;
                while !this.accept(Symbol::CloseBrace)? {
                    let fields = this.types.fields.iter();
                    let mut fields = fields.filter(|field| field.owner == owner);
                    let Some(field) = fields.nth(position).copied() else {
                        return this.fail("there are more values than fields");
                    };
                    this.initial(place.after(field.offset.into()), field.kind, chain)?;
                    position += 1;
                    if !this.accept(Symbol::Comma)? && !this.is(Symbol::CloseBrace) {
                        return this.fail("a , or a } is missing before this");
                    }
                }
                Ok(0)
            }
            _ => {
                let position = this.position();
                let nodes = this.body.nodes.len();
                let value = this.assignment()?;
                let value = this.convert(value, of)?;
                match place {
                    Place::Data(offset) => {
                        let NodeKind::Number(number) = this.body.get(value).kind else {
                            let text = "this value has to be known beforehand";
                            return Err(Failure::new(position, text));
                        };
                        let size = this.types.size(of) as usize;
                        this.write_data(offset, &number.to_le_bytes()[..size])?;
                        // Una tabla larga no cabría en el árbol.
                        this.body.nodes.truncate(nodes);
                    }
                    Place::Local(variable, offset) => {
                        this.put(variable, offset, of, value, position, chain)?;
                    }
                }
                Ok(0)
            }
        })
    }

    fn initial_array(
        &mut self,
        place: Place,
        item: TypeId,
        count: u32,
        chain: &mut Chain,
    ) -> Outcome<'a, u32> {
        let position = self.position();
        let size = self.types.size(item);
        let mut length = 0;
        if let (Kind::Text(_), Type::Integer(Integer { size: 1, .. })) =
            (self.token.kind, self.types.get(item))
        {
            while let Kind::Text(text) = self.token.kind {
                for letter in Letters(text.as_bytes()) {
                    let Ok(letter) = letter else {
                        return self.fail("this text has a \\ that means nothing");
                    };
                    if count > 0 && length == count {
                        return self.fail("this text does not fit");
                    }
                    match place.after(length.into()) {
                        Place::Data(offset) => self.write_data(offset, &[letter])?,
                        Place::Local(variable, offset) => {
                            let value = self.number(position, letter.into(), item)?;
                            self.put(variable, offset, item, value, position, chain)?;
                        }
                    }
                    length += 1;
                }
                self.advance()?;
            }
            // El cero del final puede no caber, como en C.
            return Ok(length + 1);
        }
        self.expect(
            Symbol::OpenBrace,
            "the values of an array go between { and }",
        )?;
        while !self.accept(Symbol::CloseBrace)? {
            if count > 0 && length == count {
                return self.fail("there are more values than places");
            }
            if u64::from(length + 1) * size > MAX_SIZE {
                return self.fail("this is too big");
            }
            self.initial(place.after(u64::from(length) * size), item, chain)?;
            length += 1;
            if !self.accept(Symbol::Comma)? && !self.is(Symbol::CloseBrace) {
                return self.fail("a , or a } is missing before this");
            }
        }
        if length == 0 {
            return Err(Failure::new(position, "there has to be at least one value"));
        }
        Ok(length)
    }

    fn write_data(&mut self, offset: u32, bytes: &[u8]) -> Outcome<'a, ()> {
        let written = self.image.write_data(offset as usize, bytes);
        self.room(written)
    }

    /// Una asignación a una parte de una variable, que ya está toda a cero.
    fn put(
        &mut self,
        variable: u16,
        offset: u32,
        of: TypeId,
        value: NodeId,
        position: u32,
        chain: &mut Chain,
    ) -> Outcome<'a, ()> {
        if matches!(self.body.get(value).kind, NodeKind::Number(0)) {
            return Ok(());
        }
        let target = self.part(position, variable, offset, of)?;
        let assign = self.node(position, NodeKind::Assign(target, value), of)?;
        let node = self.node(position, NodeKind::Expression(assign), TypeId::VOID)?;
        self.add_statement(chain, node)
    }

    /// Lo que hay a cierta distancia del principio de una variable.
    fn part(
        &mut self,
        position: u32,
        variable: u16,
        offset: u32,
        of: TypeId,
    ) -> Outcome<'a, NodeId> {
        let found = self.types.pointer_to(of);
        let pointer = self.room(found)?;
        let kind = NodeKind::VariableAddress(variable, offset as i32);
        let address = self.node(position, kind, pointer)?;
        self.node(position, NodeKind::Deref(address), of)
    }

    /// Las variables que se declaran dentro de una función, como las sentencias que las preparan.
    pub(crate) fn local_declaration(&mut self) -> Outcome<'a, NodeId> {
        let specifiers = self.specifiers()?;
        let mut chain = Chain::EMPTY;
        if self.accept(Symbol::Semicolon)? {
            return Ok(chain.first);
        }
        loop {
            let declared = self.declarator(specifiers.of)?;
            if self.is(Symbol::OpenParen) {
                return self.fail("functions are declared outside the others");
            }
            if specifiers.is_typedef || specifiers.is_static || specifiers.is_extern {
                self.variable(specifiers, declared)?;
            } else {
                self.local(declared, &mut chain)?;
            }
            if !self.accept(Symbol::Comma)? {
                self.semicolon()?;
                return Ok(chain.first);
            }
        }
    }

    fn local(&mut self, declared: Declared<'a>, chain: &mut Chain) -> Outcome<'a, ()> {
        let Declared { of, name, position } = declared;
        let has_value = self.accept(Symbol::Assign)?;
        if !has_value || self.types.get(of) == Type::Void {
            self.check_complete(of, position)?;
        }
        let index = self.new_variable(of, position)?;
        self.declare(position, name, Meaning::Local(index), of)?;
        if !has_value {
            return Ok(());
        }
        if self.types.is_scalar(of) {
            let value = self.assignment()?;
            let value = self.convert(value, of)?;
            let target = self.read_variable(position, index, of)?;
            let assign = self.node(position, NodeKind::Assign(target, value), of)?;
            let node = self.node(position, NodeKind::Expression(assign), TypeId::VOID)?;
            return self.add_statement(chain, node);
        }
        let clear = self.node(position, NodeKind::Clear(index), TypeId::VOID)?;
        self.add_statement(chain, clear)?;
        let count = self.initial(Place::Local(index, 0), of, chain)?;
        let of = self.with_count(of, count)?;
        self.body.variables[usize::from(index)].of = of;
        // Es la última que se ha declarado.
        if let Some(name) = self.names.last_mut() {
            name.of = of;
        }
        Ok(())
    }

    fn new_variable(&mut self, of: TypeId, position: u32) -> Outcome<'a, u16> {
        let pushed = self.body.variables.push(Variable {
            of,
            is_in_memory: !self.types.is_scalar(of),
            weight: 0,
        });
        let text = "this function has too many variables";
        let index = pushed.map_err(|_| Failure::new(position, text))?;
        Ok(index as u16)
    }

    fn function(&mut self, declared: Declared<'a>) -> Outcome<'a, ()> {
        let Declared { of, name, position } = declared;
        if !(self.types.is_scalar(of) || of == TypeId::VOID) {
            let text = "a function can only return a number, a pointer or nothing";
            return Err(Failure::new(position, text));
        }
        let mut names = [None; MAX_ARGUMENTS];
        let first = self.parameters.len();
        let is_variadic = self.parameter_list(&mut names)?;
        let count = self.parameters.len() - first;
        let known = self.find_function(name);
        let index = match known {
            Some(index) => {
                let known = self.functions[usize::from(index)];
                let start = usize::from(known.first_parameter);
                let same = known.returns == of
                    && known.is_variadic == is_variadic
                    && self.parameters[start..start + usize::from(known.parameters)]
                        == self.parameters[first..];
                self.parameters.truncate(first);
                if !same {
                    let text = "this was declared in another way before:";
                    return Err(Failure::about(position, text, name));
                }
                index
            }
            None => {
                let pushed = self.functions.push(Function {
                    name: Text::new(name),
                    returns: of,
                    first_parameter: first as u16,
                    parameters: count as u8,
                    is_variadic,
                    start: None,
                    used: None,
                    same_as: None,
                });
                let index = self.room(pushed)? as u16;
                self.declare(position, name, Meaning::Function(index), of)?;
                index
            }
        };
        if !self.is(Symbol::OpenBrace) {
            return self.semicolon();
        }
        let function = self.functions[usize::from(index)];
        if function.start.is_some() {
            return Err(Failure::about(
                position,
                "there is already something called",
                name,
            ));
        }
        // De la biblioteca solo se compila lo que se usa. Va antes quien llama que quien es llamado.
        if self.in_library && function.used.is_none() && name != library::START {
            return self.skip_block();
        }
        self.functions[usize::from(index)].start = Some(self.image.here());
        self.definition(function, position, &names)
    }

    fn find_function(&self, name: &str) -> Option<u16> {
        let mut names = self.names[self.scope..].iter();
        match names.find(|each| each.text == *name)?.meaning {
            Meaning::Function(index) => Some(index),
            _ => None,
        }
    }

    /// Apunta los tipos en `parameters`. Devuelve si acaba en puntos suspensivos.
    fn parameter_list(
        &mut self,
        names: &mut [Option<(&'a str, u32)>; MAX_ARGUMENTS],
    ) -> Outcome<'a, bool> {
        self.advance()?;
        if self.accept(Symbol::CloseParen)? {
            return Ok(false);
        }
        if self.token.kind == Kind::Word(Word::Void)
            && self.next.kind == Kind::Symbol(Symbol::CloseParen)
        {
            self.advance()?;
            self.advance()?;
            return Ok(false);
        }
        let mut count = 0;
        loop {
            if count > 0 && self.accept(Symbol::Dots)? {
                self.expect(Symbol::CloseParen, "a ) is missing before this")?;
                return Ok(true);
            }
            if !self.starts_type() {
                return self.fail("the type of a parameter goes here");
            }
            let position = self.position();
            let specifiers = self.specifiers()?;
            let mut of = self.stars(specifiers.of)?;
            let mut name = None;
            if let Kind::Name(text) = self.token.kind {
                name = Some((text, self.position()));
                self.advance()?;
            }
            of = self.brackets(of, true)?;
            // Un array se pasa como la dirección del primero.
            if let Type::Array(item, _) = self.types.get(of) {
                let found = self.types.pointer_to(item);
                of = self.room(found)?;
            }
            if !self.types.is_scalar(of) {
                let text = "only numbers and pointers can be passed";
                return Err(Failure::new(position, text));
            }
            let Some(place) = names.get_mut(count) else {
                return Err(Failure::new(position, "eight parameters at most"));
            };
            *place = name;
            count += 1;
            let pushed = self.parameters.push(of);
            self.room(pushed)?;
            if self.accept(Symbol::CloseParen)? {
                return Ok(false);
            }
            self.expect(Symbol::Comma, "a , or a ) is missing before this")?;
        }
    }

    fn skip_block(&mut self) -> Outcome<'a, ()> {
        let mut depth = 0;
        loop {
            match self.token.kind {
                Kind::Symbol(Symbol::OpenBrace) => depth += 1,
                Kind::Symbol(Symbol::CloseBrace) => depth -= 1,
                _ => {}
            }
            self.advance()?;
            if depth == 0 {
                return Ok(());
            }
        }
    }

    fn definition(
        &mut self,
        function: Function<'a>,
        position: u32,
        names: &[Option<(&'a str, u32)>; MAX_ARGUMENTS],
    ) -> Outcome<'a, ()> {
        self.start_body()?;
        self.returns = function.returns;
        self.body.parameters = usize::from(function.parameters);
        self.body.is_variadic = function.is_variadic;
        self.body.is_main = !self.in_library && function.name == *"main";
        let end = self.scoped(|this| {
            for (offset, name) in names.iter().take(this.body.parameters).enumerate() {
                let of = this.parameters[usize::from(function.first_parameter) + offset];
                let Some((name, position)) = *name else {
                    return Err(Failure::new(position, "every parameter needs a name"));
                };
                let index = this.new_variable(of, position)?;
                this.declare(position, name, Meaning::Local(index), of)?;
            }
            this.advance()?;
            this.block_contents()
        })?;
        let (first, last) = end;
        let generated = self.generator.function(
            &self.body,
            &self.types,
            &mut self.image,
            first,
            (!self.in_library).then_some((position, last)),
        );
        generated.map_err(|text| Failure::new(position, text))
    }

    /// Vacía el árbol. Fuera de las funciones también se usa, para los valores iniciales.
    fn start_body(&mut self) -> Outcome<'a, ()> {
        self.body.nodes.clear();
        self.body.variables.clear();
        self.body.cases.clear();
        self.loops = 0;
        self.breakable = 0;
        self.switch = None;
        self.switches = 0;
        self.node(0, NodeKind::Nothing, TypeId::VOID).map(drop)
    }
}
