//! Las sentencias.

use crate::ast::{Case, NodeId, NodeKind};
use crate::error::Failure;
use crate::lexer::{Kind, Symbol, Word};
use crate::parser::{Chain, Compiler, Outcome};
use crate::types::TypeId;

impl<'a> Compiler<'a> {
    /// Lo que hay hasta la llave que cierra, y dónde está esa llave.
    pub(crate) fn block_contents(&mut self) -> Outcome<'a, (NodeId, u32)> {
        let mut chain = Chain::EMPTY;
        loop {
            let position = self.position();
            if self.accept(Symbol::CloseBrace)? {
                return Ok((chain.first, position));
            }
            let node = match self.token.kind {
                Kind::End => return self.fail("a } is missing at the end"),
                Kind::Word(Word::Case | Word::Default) => self.case()?,
                _ if self.starts_type() => self.local_declaration()?,
                _ => self.statement()?,
            };
            self.add_statement(&mut chain, node)?;
        }
    }

    fn block(&mut self) -> Outcome<'a, NodeId> {
        self.nested(|this| {
            this.advance()?;
            this.scoped(Self::block_contents).map(|(first, _)| first)
        })
    }

    fn statement(&mut self) -> Outcome<'a, NodeId> {
        let position = self.position();
        let word = match self.token.kind {
            Kind::Symbol(Symbol::OpenBrace) => return self.block(),
            Kind::Symbol(Symbol::Semicolon) => {
                self.advance()?;
                return Ok(NodeId::NOTHING);
            }
            Kind::Word(word) if word != Word::Sizeof => word,
            _ => {
                let node = self.expression()?;
                self.semicolon()?;
                return self.node(position, NodeKind::Expression(node), TypeId::VOID);
            }
        };
        match word {
            Word::If => self.nested(Self::choice),
            Word::While => {
                self.advance()?;
                let condition = self.looped(Self::in_parentheses)?;
                let body = self.loop_body()?;
                let kind = NodeKind::Loop(condition, body, NodeId::NOTHING);
                self.node(position, kind, TypeId::VOID)
            }
            Word::Do => {
                self.advance()?;
                let body = self.loop_body()?;
                if !self.accept_word(Word::While)? {
                    return self.fail("the while of this do is missing");
                }
                let condition = self.looped(Self::in_parentheses)?;
                self.semicolon()?;
                self.node(position, NodeKind::LoopOnce(body, condition), TypeId::VOID)
            }
            Word::For => {
                self.advance()?;
                self.scoped(|this| this.counted_loop(position))
            }
            Word::Switch => self.choice_of_many(),
            Word::Return => {
                self.advance()?;
                let value = if self.is(Symbol::Semicolon) {
                    // En `main`, volver sin más es que ha ido bien.
                    if self.returns != TypeId::VOID && !self.body.is_main {
                        return self.fail("this function has to give something back");
                    }
                    NodeId::NOTHING
                } else if self.returns == TypeId::VOID {
                    return self.fail("this function gives nothing back");
                } else {
                    let value = self.expression()?;
                    self.convert(value, self.returns)?
                };
                self.semicolon()?;
                self.node(position, NodeKind::Return(value), TypeId::VOID)
            }
            Word::Break | Word::Continue => {
                let is_break = word == Word::Break;
                if is_break && self.breakable == 0 {
                    return self.fail("there is nothing to break out of here");
                }
                if !is_break && self.loops == 0 {
                    return self.fail("there is no loop to continue here");
                }
                self.advance()?;
                self.semicolon()?;
                let kind = if is_break {
                    NodeKind::Break
                } else {
                    NodeKind::Continue
                };
                self.node(position, kind, TypeId::VOID)
            }
            Word::Case | Word::Default => {
                self.fail("a case goes directly inside the { of its switch")
            }
            Word::Else => self.fail("there is no if for this else"),
            Word::Goto => self.fail("there is no goto"),
            _ if self.starts_type() => self.fail("a declaration needs its own { }"),
            _ => self.fail("this does not go here"),
        }
    }

    fn in_parentheses(&mut self) -> Outcome<'a, NodeId> {
        self.expect(Symbol::OpenParen, "a ( is missing before this")?;
        let condition = self.condition()?;
        self.expect(Symbol::CloseParen, "a ) is missing before this")?;
        Ok(condition)
    }

    /// Un `if` con todos sus `else if`, uno detrás de otro y no uno dentro de otro.
    fn choice(&mut self) -> Outcome<'a, NodeId> {
        let mut chain = Chain::EMPTY;
        loop {
            let position = self.position();
            self.advance()?;
            let condition = self.in_parentheses()?;
            let yes = self.nested(Self::statement)?;
            let kind = NodeKind::If(condition, yes, NodeId::NOTHING);
            let node = self.node(position, kind, TypeId::VOID)?;
            self.link(&mut chain, node);
            if !self.accept_word(Word::Else)? {
                return Ok(chain.first);
            }
            if self.token.kind != Kind::Word(Word::If) {
                let no = self.nested(Self::statement)?;
                self.link(&mut chain, no);
                return Ok(chain.first);
            }
        }
    }

    /// Lo que se hace muchas veces cuenta más al repartir los registros.
    fn looped<T>(&mut self, inside: impl FnOnce(&mut Self) -> Outcome<'a, T>) -> Outcome<'a, T> {
        self.loops += 1;
        let result = inside(self);
        self.loops -= 1;
        result
    }

    fn loop_body(&mut self) -> Outcome<'a, NodeId> {
        self.breakable += 1;
        let body = self.looped(|this| this.nested(Self::statement));
        self.breakable -= 1;
        body
    }

    fn counted_loop(&mut self, position: u32) -> Outcome<'a, NodeId> {
        self.expect(Symbol::OpenParen, "a ( is missing before this")?;
        let mut chain = Chain::EMPTY;
        let first = if self.starts_type() {
            self.local_declaration()?
        } else {
            let first = self.optional(Symbol::Semicolon)?;
            self.semicolon()?;
            self.discarded(first)?
        };
        self.add_statement(&mut chain, first)?;
        let condition = if self.is(Symbol::Semicolon) {
            NodeId::NOTHING
        } else {
            self.looped(Self::condition)?
        };
        self.semicolon()?;
        let step = self.looped(|this| this.optional(Symbol::CloseParen))?;
        let step = self.discarded(step)?;
        self.expect(Symbol::CloseParen, "a ) is missing before this")?;
        let body = self.loop_body()?;
        let kind = NodeKind::Loop(condition, body, step);
        let node = self.node(position, kind, TypeId::VOID)?;
        self.add_statement(&mut chain, node)?;
        Ok(chain.first)
    }

    fn optional(&mut self, end: Symbol) -> Outcome<'a, NodeId> {
        if self.is(end) {
            Ok(NodeId::NOTHING)
        } else {
            self.expression()
        }
    }

    fn discarded(&mut self, node: NodeId) -> Outcome<'a, NodeId> {
        if node == NodeId::NOTHING {
            return Ok(node);
        }
        let position = self.body.get(node).position;
        self.node(position, NodeKind::Expression(node), TypeId::VOID)
    }

    fn choice_of_many(&mut self) -> Outcome<'a, NodeId> {
        let position = self.position();
        self.advance()?;
        let value = self.in_parentheses()?;
        let of = self.type_of(value);
        if self.types.integer(of).is_none() {
            return Err(Failure::new(position, "a switch needs a number"));
        }
        if !self.is(Symbol::OpenBrace) {
            return self.fail("a { is missing before this");
        }
        let value = self.convert(value, TypeId::LONG)?;
        let index = self.switches;
        self.switches += 1;
        let outer = self.switch.replace(index);
        self.breakable += 1;
        let body = self.block();
        self.breakable -= 1;
        self.switch = outer;
        self.node(
            position,
            NodeKind::Switch(value, body?, index),
            TypeId::VOID,
        )
    }

    fn case(&mut self) -> Outcome<'a, NodeId> {
        let position = self.position();
        let Some(switch) = self.switch else {
            return self.fail("there is no switch around this");
        };
        let value = if self.accept_word(Word::Default)? {
            None
        } else {
            self.advance()?;
            Some(self.constant()?.0)
        };
        self.expect(Symbol::Colon, "a : is missing before this")?;
        let mut cases = self.body.cases.iter();
        if cases.any(|case| case.switch == switch && case.value == value) {
            return Err(Failure::new(position, "this case is already there"));
        }
        let pushed = self.body.cases.push(Case { switch, value });
        let text = "this function has too many cases";
        let index = pushed.map_err(|_| Failure::new(position, text))?;
        self.node(position, NodeKind::Case(index as u16), TypeId::VOID)
    }
}
