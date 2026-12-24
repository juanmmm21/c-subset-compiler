//! Las expresiones. Lo que se puede calcular ya, se calcula ya.

use crate::ast::{NodeId, NodeKind, Operation};
use crate::error::Failure;
use crate::lexer::{Kind, Letters, Symbol, Word};
use crate::library;
use crate::parser::{Chain, Compiler, Function, MAX_ARGUMENTS, Meaning, Outcome};
use crate::types::{Integer, Type, TypeId, canonical};

/// Las de dos lados. Cuanto más alto el número, más fuerte se agarran.
fn binary_operation(symbol: Symbol) -> Option<(u8, Binary)> {
    use Binary::{Greater, GreaterEqual, LogicalAnd, LogicalOr, Plain};
    Some(match symbol {
        Symbol::Or => (1, LogicalOr),
        Symbol::And => (2, LogicalAnd),
        Symbol::Bar => (3, Plain(Operation::Or)),
        Symbol::Caret => (4, Plain(Operation::Xor)),
        Symbol::Ampersand => (5, Plain(Operation::And)),
        Symbol::Equal => (6, Plain(Operation::Equal)),
        Symbol::NotEqual => (6, Plain(Operation::NotEqual)),
        Symbol::Less => (7, Plain(Operation::Less)),
        Symbol::LessEqual => (7, Plain(Operation::LessEqual)),
        Symbol::Greater => (7, Greater),
        Symbol::GreaterEqual => (7, GreaterEqual),
        Symbol::ShiftLeft => (8, Plain(Operation::ShiftLeft)),
        Symbol::ShiftRight => (8, Plain(Operation::ShiftRight)),
        Symbol::Plus => (9, Plain(Operation::Add)),
        Symbol::Minus => (9, Plain(Operation::Subtract)),
        Symbol::Star => (10, Plain(Operation::Multiply)),
        Symbol::Slash => (10, Plain(Operation::Divide)),
        Symbol::Percent => (10, Plain(Operation::Remainder)),
        _ => return None,
    })
}

#[derive(Clone, Copy)]
enum Binary {
    Plain(Operation),
    Greater,
    GreaterEqual,
    LogicalAnd,
    LogicalOr,
}

fn compound_operation(symbol: Symbol) -> Option<Operation> {
    Some(match symbol {
        Symbol::AddAssign => Operation::Add,
        Symbol::SubtractAssign => Operation::Subtract,
        Symbol::MultiplyAssign => Operation::Multiply,
        Symbol::DivideAssign => Operation::Divide,
        Symbol::RemainderAssign => Operation::Remainder,
        Symbol::AndAssign => Operation::And,
        Symbol::OrAssign => Operation::Or,
        Symbol::XorAssign => Operation::Xor,
        Symbol::ShiftLeftAssign => Operation::ShiftLeft,
        Symbol::ShiftRightAssign => Operation::ShiftRight,
        _ => return None,
    })
}

impl<'a> Compiler<'a> {
    /// Con comas. Puede no tener valor, si llama a una función `void`.
    pub(crate) fn expression(&mut self) -> Outcome<'a, NodeId> {
        let mut left = self.assignment()?;
        while self.is(Symbol::Comma) {
            let position = self.position();
            self.advance()?;
            let right = self.assignment()?;
            let of = self.type_of(right);
            left = self.node(position, NodeKind::Comma(left, right), of)?;
        }
        Ok(left)
    }

    /// Algo que es cierto o falso.
    pub(crate) fn condition(&mut self) -> Outcome<'a, NodeId> {
        let node = self.expression()?;
        self.scalar(node)
    }

    /// Un número que se sabe ya.
    pub(crate) fn constant(&mut self) -> Outcome<'a, (i64, TypeId)> {
        let position = self.position();
        let node = self.conditional()?;
        let of = self.type_of(node);
        match self.body.get(node).kind {
            NodeKind::Number(value) if self.types.integer(of).is_some() => Ok((value, of)),
            _ => Err(Failure::new(
                position,
                "this has to be a number known beforehand",
            )),
        }
    }

    pub(crate) fn assignment(&mut self) -> Outcome<'a, NodeId> {
        let left = self.conditional()?;
        let Kind::Symbol(symbol) = self.token.kind else {
            return Ok(left);
        };
        let operation = compound_operation(symbol);
        if symbol != Symbol::Assign && operation.is_none() {
            return Ok(left);
        }
        let position = self.position();
        self.advance()?;
        if symbol == Symbol::Assign && matches!(self.types.get(self.type_of(left)), Type::Struct(_))
        {
            let right = self.nested(Self::assignment)?;
            return self.copy(position, left, right);
        }
        let of = self.changeable(left, position)?;
        let right = self.nested(Self::assignment)?;
        match operation {
            None => {
                let right = self.convert(right, of)?;
                self.node(position, NodeKind::Assign(left, right), of)
            }
            Some(operation) => self.update(position, left, false, |this, old| {
                this.binary(position, operation, old, right)
            }),
        }
    }

    /// Copia un struct entero en otro. La hace la biblioteca.
    pub(crate) fn copy(&mut self, position: u32, to: NodeId, from: NodeId) -> Outcome<'a, NodeId> {
        let of = self.type_of(to);
        if self.type_of(from) != of {
            return Err(Failure::new(
                position,
                "this is not a struct of the same kind",
            ));
        }
        let size = self.known_size(of, position)?;
        let copy = self
            .functions
            .iter()
            .position(|function| function.name == library::COPY);
        // La declara la cabecera, que ya se ha leído.
        let copy = copy.unwrap_or_default();
        let used = &mut self.functions[copy].used;
        *used = used.or(Some(position));
        let mut arguments = NodeId::NOTHING;
        let size = self.number(position, size, TypeId::LONG)?;
        let (to, from) = (
            self.address_of(position, to)?,
            self.address_of(position, from)?,
        );
        for argument in [size, from, to] {
            let kind = NodeKind::Argument(argument, arguments);
            arguments = self.node(position, kind, TypeId::VOID)?;
        }
        self.node(
            position,
            NodeKind::Call(copy as u16, arguments),
            TypeId::VOID,
        )
    }

    /// El tipo de algo a lo que se le puede dar otro valor.
    fn changeable(&self, node: NodeId, position: u32) -> Outcome<'a, TypeId> {
        let of = self.type_of(node);
        let is_place = matches!(
            self.body.get(node).kind,
            NodeKind::Variable(_) | NodeKind::Deref(_)
        );
        let text = match self.types.get(of) {
            _ if !is_place => "this cannot be given a value",
            Type::Array(..) => "an array cannot be given a value whole: go one by one",
            Type::Struct(_) => "a struct has no value that can change: go field by field",
            _ => return Ok(of),
        };
        Err(Failure::new(position, text))
    }

    /// Cambia el valor de `place` por lo que diga `change` del que tenía. Con `is_after`, vale lo
    /// que había antes.
    fn update(
        &mut self,
        position: u32,
        place: NodeId,
        is_after: bool,
        change: impl FnOnce(&mut Self, NodeId) -> Outcome<'a, NodeId>,
    ) -> Outcome<'a, NodeId> {
        let of = self.type_of(place);
        let pointer = match self.body.get(place).kind {
            NodeKind::Deref(pointer) if !self.is_steady(pointer) => Some(pointer),
            _ => None,
        };
        let Some(pointer) = pointer else {
            // Leerlo dos veces no hace nada dos veces.
            let value = change(self, place)?;
            let value = self.convert(value, of)?;
            let assign = self.node(position, NodeKind::Assign(place, value), of)?;
            return if is_after {
                self.node(position, NodeKind::Before(place, assign), of)
            } else {
                Ok(assign)
            };
        };
        let old = self.node(position, NodeKind::Held(pointer), of)?;
        let value = change(self, old)?;
        let value = self.convert(value, of)?;
        let kind = if is_after {
            NodeKind::UpdateAfter(pointer, value)
        } else {
            NodeKind::Update(pointer, value)
        };
        self.node(position, kind, of)
    }

    /// Una dirección que cuesta poco calcular y no cambia nada.
    fn is_steady(&self, pointer: NodeId) -> bool {
        match self.body.get(pointer).kind {
            NodeKind::Number(_) | NodeKind::Variable(_) | NodeKind::VariableAddress(..) => true,
            NodeKind::Binary(Operation::Add, base, offset) => {
                matches!(self.body.get(offset).kind, NodeKind::Number(_))
                    && matches!(self.body.get(base).kind, NodeKind::Variable(_))
            }
            _ => false,
        }
    }

    fn conditional(&mut self) -> Outcome<'a, NodeId> {
        let condition = self.binary_from(1)?;
        if !self.is(Symbol::Question) {
            return Ok(condition);
        }
        let position = self.position();
        self.advance()?;
        let condition = self.scalar(condition)?;
        let yes = self.nested(Self::expression)?;
        self.expect(Symbol::Colon, "a : is missing before this")?;
        let no = self.nested(Self::conditional)?;
        let (yes, no) = (self.decay(yes)?, self.decay(no)?);
        let (left, right) = (self.type_of(yes), self.type_of(no));
        let (left_type, right_type) = (self.types.get(left), self.types.get(right));
        let of = match (left_type, right_type) {
            (Type::Void, Type::Void) => TypeId::VOID,
            (Type::Integer(_), Type::Integer(_)) => self.common(left, right),
            (Type::Pointer(_), Type::Pointer(target)) if target != TypeId::VOID => {
                if self.is_zero(yes) { right } else { left }
            }
            (Type::Pointer(_), Type::Pointer(_)) if self.is_zero(no) => left,
            (Type::Pointer(_), Type::Pointer(_)) => right,
            (Type::Pointer(_), _) => left,
            (_, Type::Pointer(_)) => right,
            _ => {
                return Err(Failure::new(
                    position,
                    "both sides have to be of the same type",
                ));
            }
        };
        if of == TypeId::VOID {
            return self.node(position, NodeKind::Conditional(condition, yes, no), of);
        }
        let (yes, no) = (self.convert(yes, of)?, self.convert(no, of)?);
        if let NodeKind::Number(value) = self.body.get(condition).kind {
            // Con el tipo de los dos, que ya no es el de este solo.
            return Ok(if value != 0 { yes } else { no });
        }
        self.node(position, NodeKind::Conditional(condition, yes, no), of)
    }

    fn is_zero(&self, node: NodeId) -> bool {
        matches!(self.body.get(node).kind, NodeKind::Number(0))
    }

    fn binary_from(&mut self, weakest: u8) -> Outcome<'a, NodeId> {
        let mut left = self.unary()?;
        while let Kind::Symbol(symbol) = self.token.kind {
            let Some((strength, operation)) = binary_operation(symbol) else {
                break;
            };
            if strength < weakest {
                break;
            }
            let position = self.position();
            self.advance()?;
            // Recursión de pocos niveles: los de la tabla.
            let right = self.binary_from(strength + 1)?;
            left = match operation {
                Binary::Plain(operation) => self.binary(position, operation, left, right)?,
                Binary::Greater => self.binary(position, Operation::Less, right, left)?,
                Binary::GreaterEqual => self.binary(position, Operation::LessEqual, right, left)?,
                Binary::LogicalAnd | Binary::LogicalOr => {
                    let is_and = matches!(operation, Binary::LogicalAnd);
                    self.logical(position, is_and, left, right)?
                }
            };
        }
        Ok(left)
    }

    fn logical(
        &mut self,
        position: u32,
        is_and: bool,
        left: NodeId,
        right: NodeId,
    ) -> Outcome<'a, NodeId> {
        let (left, right) = (self.scalar(left)?, self.scalar(right)?);
        if let NodeKind::Number(value) = self.body.get(left).kind {
            if (value != 0) != is_and {
                return self.number(position, i64::from(!is_and), TypeId::INT);
            }
            let zero = self.number(position, 0, TypeId::INT)?;
            return self.binary(position, Operation::NotEqual, right, zero);
        }
        let kind = if is_and {
            NodeKind::And(left, right)
        } else {
            NodeKind::Or(left, right)
        };
        self.node(position, kind, TypeId::INT)
    }

    fn unary(&mut self) -> Outcome<'a, NodeId> {
        let position = self.position();
        let symbol = match self.token.kind {
            Kind::Word(Word::Sizeof) => return self.nested(Self::size_of),
            Kind::Symbol(symbol) => symbol,
            _ => return self.postfix(),
        };
        match symbol {
            Symbol::OpenParen => {
                let Compiler { next, .. } = self;
                let is_type = match next.kind {
                    Kind::Word(word) => word != Word::Sizeof,
                    Kind::Name(name) => self
                        .find_name(name)
                        .is_some_and(|name| matches!(name.meaning, Meaning::Type)),
                    _ => false,
                };
                if !is_type {
                    return self.postfix();
                }
                self.advance()?;
                let of = self.type_name()?;
                self.expect(Symbol::CloseParen, "a ) is missing before this")?;
                let value = self.nested(Self::unary)?;
                self.cast(position, value, of)
            }
            Symbol::Plus | Symbol::Minus | Symbol::Tilde | Symbol::Bang => {
                self.advance()?;
                let value = self.nested(Self::unary)?;
                if symbol == Symbol::Bang {
                    let value = self.scalar(value)?;
                    let zero = self.number(position, 0, TypeId::INT)?;
                    return self.binary(position, Operation::Equal, value, zero);
                }
                let value = self.integer(value, position)?;
                let of = self.type_of(value);
                match symbol {
                    Symbol::Minus => {
                        let zero = self.number(position, 0, of)?;
                        self.binary(position, Operation::Subtract, zero, value)
                    }
                    Symbol::Tilde => {
                        let ones = self.number(position, -1, of)?;
                        self.binary(position, Operation::Xor, value, ones)
                    }
                    _ => Ok(value),
                }
            }
            Symbol::Star => {
                self.advance()?;
                let pointer = self.nested(Self::unary)?;
                self.follow(position, pointer)
            }
            Symbol::Ampersand => {
                self.advance()?;
                let place = self.nested(Self::unary)?;
                self.address_of(position, place)
            }
            Symbol::Increment | Symbol::Decrement => {
                self.advance()?;
                let place = self.nested(Self::unary)?;
                self.step(position, place, symbol == Symbol::Increment, false)
            }
            _ => self.postfix(),
        }
    }

    fn size_of(&mut self) -> Outcome<'a, NodeId> {
        let position = self.position();
        self.advance()?;
        let is_type = self.is(Symbol::OpenParen)
            && match self.next.kind {
                Kind::Word(word) => word != Word::Sizeof,
                Kind::Name(name) => self
                    .find_name(name)
                    .is_some_and(|name| matches!(name.meaning, Meaning::Type)),
                _ => false,
            };
        let of = if is_type {
            self.advance()?;
            let of = self.type_name()?;
            self.expect(Symbol::CloseParen, "a ) is missing before this")?;
            of
        } else {
            let node = self.unary()?;
            self.type_of(node)
        };
        let size = self.types.size(of);
        if size == 0 {
            return Err(Failure::new(position, "this has no size"));
        }
        self.number(position, size as i64, TypeId::UNSIGNED_LONG)
    }

    fn step(
        &mut self,
        position: u32,
        place: NodeId,
        is_up: bool,
        is_after: bool,
    ) -> Outcome<'a, NodeId> {
        self.changeable(place, position)?;
        self.update(position, place, is_after, |this, old| {
            let one = this.number(position, 1, TypeId::INT)?;
            let operation = if is_up {
                Operation::Add
            } else {
                Operation::Subtract
            };
            this.binary(position, operation, old, one)
        })
    }

    fn postfix(&mut self) -> Outcome<'a, NodeId> {
        let mut node = self.primary()?;
        loop {
            let position = self.position();
            let Kind::Symbol(symbol) = self.token.kind else {
                return Ok(node);
            };
            match symbol {
                Symbol::OpenBracket => {
                    self.advance()?;
                    let index = self.nested(Self::expression)?;
                    self.expect(Symbol::CloseBracket, "a ] is missing before this")?;
                    let pointer = self.binary(position, Operation::Add, node, index)?;
                    node = self.follow(position, pointer)?;
                }
                Symbol::Dot | Symbol::Arrow => {
                    self.advance()?;
                    let pointer = if symbol == Symbol::Dot {
                        if !matches!(self.types.get(self.type_of(node)), Type::Struct(_)) {
                            return Err(Failure::new(position, "this is not a struct"));
                        }
                        self.address_of(position, node)?
                    } else {
                        self.decay(node)?
                    };
                    node = self.member(position, pointer)?;
                }
                Symbol::Increment | Symbol::Decrement => {
                    self.advance()?;
                    node = self.step(position, node, symbol == Symbol::Increment, true)?;
                }
                Symbol::OpenParen => return self.fail("only functions can be called"),
                _ => return Ok(node),
            }
        }
    }

    fn member(&mut self, position: u32, pointer: NodeId) -> Outcome<'a, NodeId> {
        let target = self.types.target(self.type_of(pointer));
        let Some(Type::Struct(owner)) = target.map(|target| self.types.get(target)) else {
            return Err(Failure::new(position, "this does not point to a struct"));
        };
        let place = self.position();
        let name = self.name()?;
        let Some(field) = self.types.field(owner, name) else {
            return Err(Failure::about(
                place,
                "this struct has no field called",
                name,
            ));
        };
        let found = self.types.pointer_to(field.kind);
        let of = self.room(found)?;
        let address = self.shifted(position, pointer, field.offset.into(), of)?;
        self.node(position, NodeKind::Deref(address), field.kind)
    }

    fn primary(&mut self) -> Outcome<'a, NodeId> {
        let position = self.position();
        match self.token.kind {
            Kind::Number(value, is_long, is_unsigned) => {
                self.advance()?;
                let of = match (is_long, is_unsigned) {
                    (false, false) => TypeId::INT,
                    (false, true) => TypeId::UNSIGNED,
                    (true, false) => TypeId::LONG,
                    (true, true) => TypeId::UNSIGNED_LONG,
                };
                self.number(position, value as i64, of)
            }
            Kind::Character(value) => {
                self.advance()?;
                self.number(position, value.into(), TypeId::INT)
            }
            Kind::Text(_) => self.text(position),
            Kind::Symbol(Symbol::OpenParen) => {
                self.advance()?;
                let node = self.nested(Self::expression)?;
                self.expect(Symbol::CloseParen, "a ) is missing before this")?;
                Ok(node)
            }
            Kind::Name(name) => {
                self.advance()?;
                self.named(position, name)
            }
            _ => self.fail("a value goes here"),
        }
    }

    fn text(&mut self, position: u32) -> Outcome<'a, NodeId> {
        let start = self.image.constants();
        let mut length = 0;
        while let Kind::Text(text) = self.token.kind {
            for letter in Letters(text.as_bytes()) {
                let Ok(letter) = letter else {
                    return self.fail("this text has a \\ that means nothing");
                };
                let added = self.image.add_constant(letter);
                self.room(added)?;
                length += 1;
            }
            self.advance()?;
        }
        let added = self.image.add_constant(0);
        self.room(added)?;
        let found = self.types.find(Type::Array(TypeId::CHAR, length + 1));
        let of = self.room(found)?;
        let found = self.types.pointer_to(TypeId::CHAR);
        let pointer = self.room(found)?;
        let address = self.number(position, start, pointer)?;
        self.node(position, NodeKind::Deref(address), of)
    }

    fn named(&mut self, position: u32, name: &'a str) -> Outcome<'a, NodeId> {
        if self.in_library && self.is(Symbol::OpenParen) {
            if name == library::SYSTEM_CALL {
                let arguments = self.arguments(position, None)?;
                return self.node(position, NodeKind::SystemCall(arguments), TypeId::LONG);
            }
            if name == library::REST_ARGUMENTS {
                self.arguments(position, None)?;
                let found = self.types.pointer_to(TypeId::LONG);
                let of = self.room(found)?;
                return self.node(position, NodeKind::RestArguments, of);
            }
        }
        let Some(known) = self.find_name(name) else {
            return Err(Failure::about(position, "there is nothing called", name));
        };
        match known.meaning {
            Meaning::Constant(value) => self.number(position, value, known.of),
            Meaning::Local(index) => self.read_variable(position, index, known.of),
            Meaning::Global(address) => {
                let found = self.types.pointer_to(known.of);
                let pointer = self.room(found)?;
                let address = self.number(position, address, pointer)?;
                self.node(position, NodeKind::Deref(address), known.of)
            }
            Meaning::Function(index) => {
                if !self.is(Symbol::OpenParen) {
                    let text = "a function can only be called, with ( )";
                    return Err(Failure::new(position, text));
                }
                let place = &mut self.functions[usize::from(index)];
                place.used = place.used.or(Some(position));
                let function = *place;
                let arguments = self.arguments(position, Some(function))?;
                self.node(position, NodeKind::Call(index, arguments), function.returns)
            }
            Meaning::Type => Err(Failure::about(
                position,
                "this is a type, not a value:",
                name,
            )),
        }
    }

    /// Sin función, se pasan tal cual: es para la biblioteca.
    fn arguments(&mut self, position: u32, function: Option<Function<'a>>) -> Outcome<'a, NodeId> {
        self.advance()?;
        let expected = function.map_or(0, |function| usize::from(function.parameters));
        let takes_more = function.is_none_or(|function| function.is_variadic);
        let mut chain = Chain::EMPTY;
        let mut count = 0;
        while !self.accept(Symbol::CloseParen)? {
            if count > 0 {
                self.expect(Symbol::Comma, "a , or a ) is missing before this")?;
            }
            if count == MAX_ARGUMENTS {
                return self.fail("eight arguments at most");
            }
            let place = self.position();
            let value = self.nested(Self::assignment)?;
            let value = match function {
                Some(function) if count < expected => {
                    let of = self.parameters[usize::from(function.first_parameter) + count];
                    self.convert(value, of)?
                }
                _ if !takes_more => {
                    return Err(Failure::new(place, "this function does not take so much"));
                }
                _ => {
                    let value = self.scalar(value)?;
                    let of = self.promoted(self.type_of(value));
                    self.convert(value, of)?
                }
            };
            let kind = NodeKind::Argument(value, NodeId::NOTHING);
            let node = self.node(place, kind, TypeId::VOID)?;
            self.link(&mut chain, node);
            count += 1;
        }
        if count < expected {
            return Err(Failure::new(position, "this function needs more than that"));
        }
        Ok(chain.first)
    }

    pub(crate) fn number(&mut self, position: u32, value: i64, of: TypeId) -> Outcome<'a, NodeId> {
        let value = match self.types.integer(of) {
            Some(integer) => canonical(value, integer),
            None => value,
        };
        self.node(position, NodeKind::Number(value), of)
    }

    pub(crate) fn read_variable(
        &mut self,
        position: u32,
        index: u16,
        of: TypeId,
    ) -> Outcome<'a, NodeId> {
        let weight = 1 << (3 * self.loops.min(6));
        let variable = &mut self.body.variables[usize::from(index)];
        variable.weight = variable.weight.saturating_add(weight);
        self.node(position, NodeKind::Variable(index), of)
    }

    pub(crate) fn type_of(&self, node: NodeId) -> TypeId {
        self.body.get(node).of
    }

    /// Lo que hay donde apunta.
    fn follow(&mut self, position: u32, pointer: NodeId) -> Outcome<'a, NodeId> {
        let pointer = self.decay(pointer)?;
        let Some(target) = self.types.target(self.type_of(pointer)) else {
            return Err(Failure::new(position, "this is not a pointer"));
        };
        if self.types.size(target) == 0 {
            return Err(Failure::new(
                position,
                "it is not known what this points to",
            ));
        }
        self.node(position, NodeKind::Deref(pointer), target)
    }

    fn address_of(&mut self, position: u32, place: NodeId) -> Outcome<'a, NodeId> {
        let found = self.types.pointer_to(self.type_of(place));
        let of = self.room(found)?;
        self.address(position, place, of)
    }

    fn address(&mut self, position: u32, place: NodeId, of: TypeId) -> Outcome<'a, NodeId> {
        match self.body.get(place).kind {
            NodeKind::Variable(index) => {
                self.body.variables[usize::from(index)].is_in_memory = true;
                self.node(position, NodeKind::VariableAddress(index, 0), of)
            }
            NodeKind::Deref(pointer) => self.retyped(pointer, of),
            _ => Err(Failure::new(
                position,
                "this is not kept anywhere, so it has no address",
            )),
        }
    }

    /// Lo mismo, con otro tipo de puntero.
    fn retyped(&mut self, node: NodeId, of: TypeId) -> Outcome<'a, NodeId> {
        let known = self.body.get(node);
        match known.kind {
            _ if known.of == of => Ok(node),
            NodeKind::Number(_) | NodeKind::VariableAddress(..) | NodeKind::Binary(..) => {
                self.node(known.position, known.kind, of)
            }
            _ => self.node(known.position, NodeKind::Convert(node), of),
        }
    }

    /// Una dirección un poco más allá.
    fn shifted(
        &mut self,
        position: u32,
        pointer: NodeId,
        distance: i64,
        of: TypeId,
    ) -> Outcome<'a, NodeId> {
        if distance == 0 {
            return self.retyped(pointer, of);
        }
        let kind = match self.body.get(pointer).kind {
            NodeKind::Number(address) => NodeKind::Number(address.wrapping_add(distance)),
            NodeKind::VariableAddress(index, offset)
                if i32::try_from(i64::from(offset) + distance).is_ok() =>
            {
                NodeKind::VariableAddress(index, offset + distance as i32)
            }
            NodeKind::Binary(Operation::Add, base, offset) => match self.body.get(offset).kind {
                NodeKind::Number(known) => {
                    let offset =
                        self.number(position, known.wrapping_add(distance), TypeId::LONG)?;
                    NodeKind::Binary(Operation::Add, base, offset)
                }
                _ => self.plus(position, pointer, distance)?,
            },
            _ => self.plus(position, pointer, distance)?,
        };
        self.node(position, kind, of)
    }

    fn plus(&mut self, position: u32, pointer: NodeId, distance: i64) -> Outcome<'a, NodeKind> {
        let distance = self.number(position, distance, TypeId::LONG)?;
        Ok(NodeKind::Binary(Operation::Add, pointer, distance))
    }

    /// Un array se usa como la dirección de su primer elemento.
    fn decay(&mut self, node: NodeId) -> Outcome<'a, NodeId> {
        let Type::Array(item, _) = self.types.get(self.type_of(node)) else {
            return Ok(node);
        };
        let found = self.types.pointer_to(item);
        let of = self.room(found)?;
        self.address(self.body.get(node).position, node, of)
    }

    /// Un número o un puntero.
    fn scalar(&mut self, node: NodeId) -> Outcome<'a, NodeId> {
        let node = self.decay(node)?;
        let position = self.body.get(node).position;
        match self.types.get(self.type_of(node)) {
            Type::Void => Err(Failure::new(position, "this gives no value")),
            Type::Struct(_) => Err(Failure::new(position, "a struct cannot be used whole")),
            _ => Ok(node),
        }
    }

    fn promoted(&self, of: TypeId) -> TypeId {
        match self.types.integer(of) {
            Some(integer) if integer.size < 4 => TypeId::INT,
            _ => of,
        }
    }

    /// Un número, y al menos `int`.
    fn integer(&mut self, node: NodeId, position: u32) -> Outcome<'a, NodeId> {
        let node = self.scalar(node)?;
        if self.types.integer(self.type_of(node)).is_none() {
            return Err(Failure::new(position, "this cannot be done with a pointer"));
        }
        let of = self.promoted(self.type_of(node));
        self.convert(node, of)
    }

    /// El tipo en el que se opera con dos números.
    fn common(&self, left: TypeId, right: TypeId) -> TypeId {
        let (left, right) = (self.promoted(left), self.promoted(right));
        match (self.types.integer(left), self.types.integer(right)) {
            (Some(a), Some(b)) if a.size == b.size => {
                if a.is_signed {
                    right
                } else {
                    left
                }
            }
            (Some(a), Some(b)) if a.size > b.size => left,
            _ => right,
        }
    }

    /// Lo que C hace solo. Lo que en C sería sospechoso, aquí es un error.
    pub(crate) fn convert(&mut self, node: NodeId, to: TypeId) -> Outcome<'a, NodeId> {
        let node = self.scalar(node)?;
        let from = self.type_of(node);
        let position = self.body.get(node).position;
        let text = match (self.types.get(from), self.types.get(to)) {
            _ if from == to => return Ok(node),
            (Type::Integer(_), Type::Integer(_)) => return self.cast(position, node, to),
            (Type::Pointer(a), Type::Pointer(b)) => {
                let is_letter = |of| self.types.size(of) == 1 && self.types.integer(of).is_some();
                let is_any = |of| of == TypeId::VOID;
                if is_any(a) || is_any(b) || (is_letter(a) && is_letter(b)) {
                    return self.retyped(node, to);
                }
                "this points to something of another type"
            }
            (Type::Integer(_), Type::Pointer(_)) if self.is_zero(node) => {
                return self.cast(position, node, to);
            }
            (Type::Integer(_), Type::Pointer(_)) => "a pointer goes here, and this is a number",
            (Type::Pointer(_), Type::Integer(_)) => "a number goes here, and this is a pointer",
            (_, Type::Void) => "this function gives nothing back",
            _ => "this is not of the right type",
        };
        Err(Failure::new(position, text))
    }

    fn cast(&mut self, position: u32, node: NodeId, to: TypeId) -> Outcome<'a, NodeId> {
        if to == TypeId::VOID {
            let nothing = self.node(position, NodeKind::Nothing, to)?;
            return self.node(position, NodeKind::Comma(node, nothing), to);
        }
        let node = self.scalar(node)?;
        let from = self.type_of(node);
        if !self.types.is_scalar(to) {
            let text = "things can only be turned into numbers and pointers";
            return Err(Failure::new(position, text));
        }
        if from == to {
            return Ok(node);
        }
        if let NodeKind::Number(value) = self.body.get(node).kind {
            let value = self.extended(value, from, to);
            return self.number(position, value, to);
        }
        self.node(position, NodeKind::Convert(node), to)
    }

    /// Un `unsigned` lleva el signo extendido: al crecer hay que quitárselo.
    fn extended(&self, value: i64, from: TypeId, to: TypeId) -> i64 {
        let is_unsigned = from == TypeId::UNSIGNED;
        if is_unsigned && self.types.size(to) == 8 {
            i64::from(value as u32)
        } else {
            value
        }
    }

    pub(crate) fn binary(
        &mut self,
        position: u32,
        operation: Operation,
        left: NodeId,
        right: NodeId,
    ) -> Outcome<'a, NodeId> {
        let (left, right) = (self.scalar(left)?, self.scalar(right)?);
        let (left_type, right_type) = (self.type_of(left), self.type_of(right));
        let targets = (self.types.target(left_type), self.types.target(right_type));
        if targets != (None, None) {
            return self.with_pointers(position, operation, left, right);
        }
        let is_shift = matches!(operation, Operation::ShiftLeft | Operation::ShiftRight);
        let of = if is_shift {
            self.promoted(left_type)
        } else {
            self.common(left_type, right_type)
        };
        let left = self.convert(left, of)?;
        let right = if is_shift {
            self.integer(right, position)?
        } else {
            self.convert(right, of)?
        };
        let result = match operation {
            Operation::Equal | Operation::NotEqual | Operation::Less | Operation::LessEqual => {
                TypeId::INT
            }
            _ => of,
        };
        let (left_kind, right_kind) = (self.body.get(left).kind, self.body.get(right).kind);
        if let (NodeKind::Number(a), NodeKind::Number(b), Some(integer)) =
            (left_kind, right_kind, self.types.integer(of))
        {
            if b == 0 && matches!(operation, Operation::Divide | Operation::Remainder) {
                return Err(Failure::new(position, "this divides by zero"));
            }
            return self.number(position, calculate(operation, a, b, integer), result);
        }
        self.node(position, NodeKind::Binary(operation, left, right), result)
    }

    fn with_pointers(
        &mut self,
        position: u32,
        operation: Operation,
        left: NodeId,
        right: NodeId,
    ) -> Outcome<'a, NodeId> {
        let (left_type, right_type) = (self.type_of(left), self.type_of(right));
        let targets = (self.types.target(left_type), self.types.target(right_type));
        match (operation, targets) {
            (Operation::Add, (Some(_), None)) => {
                self.move_pointer(position, left, right, Operation::Add)
            }
            (Operation::Add, (None, Some(_))) => {
                self.move_pointer(position, right, left, Operation::Add)
            }
            (Operation::Subtract, (Some(_), None)) => {
                self.move_pointer(position, left, right, Operation::Subtract)
            }
            (Operation::Subtract, (Some(target), Some(other))) if target == other => {
                let size = self.known_size(target, position)?;
                let (left, right) = (
                    self.cast(position, left, TypeId::LONG)?,
                    self.cast(position, right, TypeId::LONG)?,
                );
                let distance = self.binary(position, Operation::Subtract, left, right)?;
                // Entre elementos de un mismo array la cuenta es exacta.
                let (operation, by) = if size > 0 && size & (size - 1) == 0 {
                    (Operation::ShiftRight, i64::from(size.trailing_zeros()))
                } else {
                    (Operation::Divide, size)
                };
                let by = self.number(position, by, TypeId::LONG)?;
                self.binary(position, operation, distance, by)
            }
            (
                Operation::Equal | Operation::NotEqual | Operation::Less | Operation::LessEqual,
                _,
            ) => {
                let is_generic = targets.0.is_none_or(|target| target == TypeId::VOID);
                let of = if is_generic && targets.1.is_some() {
                    right_type
                } else {
                    left_type
                };
                let (left, right) = (self.convert(left, of)?, self.convert(right, of)?);
                self.node(
                    position,
                    NodeKind::Binary(operation, left, right),
                    TypeId::INT,
                )
            }
            _ => Err(Failure::new(position, "this cannot be done with a pointer")),
        }
    }

    fn known_size(&self, target: TypeId, position: u32) -> Outcome<'a, i64> {
        match self.types.size(target) {
            0 => Err(Failure::new(
                position,
                "it is not known what this points to",
            )),
            size => Ok(size as i64),
        }
    }

    fn move_pointer(
        &mut self,
        position: u32,
        pointer: NodeId,
        count: NodeId,
        operation: Operation,
    ) -> Outcome<'a, NodeId> {
        let of = self.type_of(pointer);
        let target = self.types.target(of).unwrap_or(TypeId::VOID);
        let size = self.known_size(target, position)?;
        let count = self.convert(count, TypeId::LONG)?;
        let size = self.number(position, size, TypeId::LONG)?;
        let distance = self.binary(position, Operation::Multiply, count, size)?;
        if let NodeKind::Number(distance) = self.body.get(distance).kind {
            let distance = if operation == Operation::Subtract {
                distance.wrapping_neg()
            } else {
                distance
            };
            return self.shifted(position, pointer, distance, of);
        }
        self.node(position, NodeKind::Binary(operation, pointer, distance), of)
    }
}

/// Lo mismo que haría la máquina.
fn calculate(operation: Operation, left: i64, right: i64, of: Integer) -> i64 {
    let bits = u32::from(of.size) * 8;
    let (unsigned_left, unsigned_right) = (left as u64, right as u64);
    let amount = right as u32 & (bits - 1);
    match operation {
        Operation::Add => left.wrapping_add(right),
        Operation::Subtract => left.wrapping_sub(right),
        Operation::Multiply => left.wrapping_mul(right),
        Operation::And => left & right,
        Operation::Or => left | right,
        Operation::Xor => left ^ right,
        Operation::ShiftLeft => left << amount,
        Operation::Equal => i64::from(left == right),
        Operation::NotEqual => i64::from(left != right),
        Operation::Less if of.is_signed => i64::from(left < right),
        Operation::Less => i64::from(unsigned_left < unsigned_right),
        Operation::LessEqual if of.is_signed => i64::from(left <= right),
        Operation::LessEqual => i64::from(unsigned_left <= unsigned_right),
        // Dividir por cero ya se ha descartado.
        Operation::Divide if of.is_signed => left.wrapping_div(right),
        Operation::Remainder if of.is_signed => left.wrapping_rem(right),
        Operation::ShiftRight if of.is_signed => left >> amount,
        Operation::Divide if bits == 32 => i64::from(left as u32 / right as u32),
        Operation::Divide => (unsigned_left / unsigned_right) as i64,
        Operation::Remainder if bits == 32 => i64::from(left as u32 % right as u32),
        Operation::Remainder => (unsigned_left % unsigned_right) as i64,
        Operation::ShiftRight if bits == 32 => i64::from(left as u32 >> amount),
        Operation::ShiftRight => (unsigned_left >> amount) as i64,
    }
}
