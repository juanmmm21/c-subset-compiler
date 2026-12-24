//! Del árbol de una función a sus instrucciones.
//!
//! Las variables más usadas viven en registros y lo que se está calculando, en los temporales, de
//! izquierda a derecha: calcular a profundidad `d` usa del `d` en adelante y respeta los de antes.
//! El destino de un cálculo se escribe siempre lo último, así que puede ser la propia variable que
//! se está leyendo.

use crate::arena::{Arena, Full};
use crate::ast::{Body, NodeId, NodeKind, Operation};
use crate::image::Image;
use crate::machine::{
    Alu, Condition, RETURN, Register, SAVED, SYSTEM_CALL, TEMPORARIES, alu, alu_number, branch,
    is_short, jump, load, load_upper, store,
};
use crate::types::{Integer, Type, TypeId, Types};

type Outcome<T> = Result<T, &'static str>;

const LAST: usize = TEMPORARIES.len() - 1;
/// La pila de los programas es de 16 KiB.
const MAX_FRAME: u64 = 12 << 10;
const NOWHERE: u32 = u32::MAX;
const MAX_VARIABLES: usize = 256;

impl From<Full> for &'static str {
    fn from(_: Full) -> &'static str {
        "the program is too big for this compiler"
    }
}

/// Dónde vive una variable.
#[derive(Clone, Copy, Debug)]
enum Home {
    /// No se usa.
    Nowhere,
    Register(Register),
    /// Desde la pila.
    Memory(u32),
}

#[derive(Clone, Copy, Debug)]
struct Fixup {
    at: u32,
    label: Label,
    is_branch: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Label(u16);

/// Lo que no se sabe hasta el final. Se supone lo mínimo y, si no basta, se repite la función.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Needs {
    /// Huecos en la pila para lo que no cabe en los temporales.
    slots: usize,
    /// Algún salto no llega.
    is_far: bool,
    calls: bool,
}

/// Una dirección lista para leer o escribir.
#[derive(Clone, Copy, Debug)]
struct Place {
    base: Register,
    offset: i32,
}

#[derive(Clone, Copy, Debug)]
enum Kept {
    Register(Register),
    Slot(usize),
}

pub(crate) struct Generator {
    labels: Arena<u32, 2048>,
    fixups: Arena<Fixup, 4096>,
    homes: [Home; MAX_VARIABLES],
    /// Lo que valen los `Held` que se están usando.
    held: Arena<(NodeId, Kept), 32>,
}

impl Generator {
    pub const fn new() -> Generator {
        Generator {
            labels: Arena::new(NOWHERE),
            fixups: Arena::new(Fixup {
                at: 0,
                label: Label(0),
                is_branch: false,
            }),
            homes: [Home::Nowhere; MAX_VARIABLES],
            held: Arena::new((NodeId::NOTHING, Kept::Slot(0))),
        }
    }

    /// `lines` es dónde empieza y dónde acaba en el texto, si es del programa.
    pub fn function(
        &mut self,
        body: &Body,
        types: &Types,
        image: &mut Image,
        first: NodeId,
        lines: Option<(u32, u32)>,
    ) -> Outcome<()> {
        let start = image.here();
        let mut assumed = Needs::default();
        loop {
            self.labels.clear();
            self.fixups.clear();
            self.held.clear();
            image.back_to(start);
            let mut work = Work {
                body,
                types,
                image,
                generator: self,
                assumed,
                needed: Needs::default(),
                extra_slots: 0,
                rest: 0,
                epilogue: Label(0),
                exit: None,
                next: None,
                has_lines: lines.is_some(),
            };
            let needed = work.function(first, lines.unwrap_or_default())?;
            let enough = Needs {
                slots: assumed.slots.max(needed.slots),
                is_far: assumed.is_far || needed.is_far,
                calls: assumed.calls || needed.calls,
            };
            if enough == assumed {
                return Ok(());
            }
            assumed = enough;
        }
    }
}

struct Work<'w, 'a> {
    body: &'w Body,
    types: &'w Types<'a>,
    image: &'w mut Image,
    generator: &'w mut Generator,
    assumed: Needs,
    needed: Needs,
    /// Los que se están usando ahora, además de los que guardan los temporales.
    extra_slots: usize,
    /// Dónde se han dejado los argumentos, si puede haber más de los que tienen nombre.
    rest: u32,
    epilogue: Label,
    /// A dónde van `break` y `continue`.
    exit: Option<Label>,
    next: Option<Label>,
    has_lines: bool,
}

impl Work<'_, '_> {
    fn function(&mut self, first: NodeId, lines: (u32, u32)) -> Outcome<Needs> {
        // Los primeros son los `case`, que ya vienen numerados.
        for _ in 0..self.body.cases.len() {
            self.label()?;
        }
        self.epilogue = self.label()?;
        let (saved, mut size) = self.find_homes();
        if self.body.is_variadic {
            self.rest = size as u32;
            size += 64;
        }
        let saved_at = size;
        size += saved as u64 * 8;
        if self.assumed.calls {
            size += 8;
        }
        size = size.next_multiple_of(16);
        if size > MAX_FRAME {
            return Err("the variables of this function do not fit in the stack");
        }
        let frame = size as i64;

        self.mark(lines.0)?;
        self.move_stack(-frame)?;
        for (index, register) in SAVED.iter().take(saved).enumerate() {
            self.store_slot(*register, saved_at as u32 + index as u32 * 8, 3)?;
        }
        if self.assumed.calls {
            self.store_slot(Register::RETURN, frame as u32 - 8, 3)?;
        }
        if self.body.is_variadic {
            for index in 0..8 {
                self.store_slot(Register::argument(index), self.rest + index as u32 * 8, 3)?;
            }
        }
        for index in 0..self.body.parameters {
            let from = Register::argument(index);
            match self.generator.homes[index] {
                Home::Nowhere => {}
                Home::Register(register) => self.copy(register, from)?,
                Home::Memory(offset) => {
                    let width = self.width(self.body.variables[index].of);
                    self.store_slot(from, offset, width & 3)?;
                }
            }
        }

        self.statement(first)?;

        self.mark(lines.1)?;
        if self.body.is_main {
            self.constant(Register::argument(0), 0)?;
        }
        self.bind(self.epilogue)?;
        for (index, register) in SAVED.iter().take(saved).enumerate() {
            self.load_slot(*register, saved_at as u32 + index as u32 * 8, 3)?;
        }
        if self.assumed.calls {
            self.load_slot(Register::RETURN, frame as u32 - 8, 3)?;
        }
        self.move_stack(frame)?;
        self.emit(RETURN)?;
        self.resolve();
        Ok(self.needed)
    }

    /// Reparte las variables. Devuelve cuántos registros usan y lo que ocupan en la pila los huecos
    /// y las que no han tenido sitio.
    fn find_homes(&mut self) -> (usize, u64) {
        let variables = &self.body.variables;
        let homes = &mut self.generator.homes;
        *homes = [Home::Nowhere; MAX_VARIABLES];
        let mut saved = 0;
        for register in SAVED {
            let candidates = variables.iter().enumerate().filter(|(index, variable)| {
                !variable.is_in_memory
                    && variable.weight > 0
                    && matches!(homes[*index], Home::Nowhere)
            });
            // Entre iguales, la primera.
            let best = candidates.rev().max_by_key(|(_, variable)| variable.weight);
            let Some((index, _)) = best else {
                break;
            };
            homes[index] = Home::Register(register);
            saved += 1;
        }
        let mut size = self.assumed.slots as u64 * 8;
        for (index, variable) in variables.iter().enumerate() {
            let is_used = variable.is_in_memory || variable.weight > 0;
            if is_used && matches!(homes[index], Home::Nowhere) {
                homes[index] = Home::Memory(size as u32);
                size += self.types.size(variable.of).next_multiple_of(8);
            }
        }
        (saved, size)
    }

    fn emit(&mut self, instruction: u32) -> Outcome<()> {
        self.image.code.push(instruction)?;
        Ok(())
    }

    fn mark(&mut self, position: u32) -> Outcome<()> {
        self.image.mark(self.has_lines.then_some(position))?;
        Ok(())
    }

    fn mark_node(&mut self, node: NodeId) -> Outcome<()> {
        self.mark(self.body.get(node).position)
    }

    fn label(&mut self) -> Outcome<Label> {
        let index = self.generator.labels.push(NOWHERE);
        let index = index.map_err(|_| "this function is too long: split it in several")?;
        Ok(Label(index as u16))
    }

    /// El sitio de la etiqueta es este.
    fn bind(&mut self, label: Label) -> Outcome<()> {
        let here = self.image.here();
        let is_target = self.generator.labels.contains(&here);
        // Saltar a la instrucción siguiente no hace nada.
        if let Some(last) = self.generator.fixups.last()
            && last.label == label
            && !last.is_branch
            && last.at + 1 == here
            && !is_target
            && !self.assumed.is_far
        {
            let fixups = self.generator.fixups.len() - 1;
            self.generator.fixups.truncate(fixups);
            self.image.code.truncate(here as usize - 1);
        }
        self.generator.labels[usize::from(label.0)] = self.image.here();
        Ok(())
    }

    fn jump(&mut self, label: Label) -> Outcome<()> {
        self.fixup(label, false)
    }

    fn fixup(&mut self, label: Label, is_branch: bool) -> Outcome<()> {
        let at = self.image.here();
        self.generator.fixups.push(Fixup {
            at,
            label,
            is_branch,
        })?;
        self.emit(0)
    }

    fn branch(
        &mut self,
        condition: Condition,
        left: Register,
        right: Register,
        label: Label,
    ) -> Outcome<()> {
        if self.assumed.is_far {
            // Al revés y por encima de un salto que llega a cualquier parte.
            if let Some(skip) = branch(condition.opposite(), left, right, 8) {
                self.emit(skip)?;
            }
            return self.jump(label);
        }
        let at = self.image.here() as usize;
        self.fixup(label, true)?;
        // La distancia se pone al final.
        if let Some(instruction) = branch(condition, left, right, 0) {
            self.image.code[at] = instruction;
        }
        Ok(())
    }

    fn resolve(&mut self) {
        for fixup in self.generator.fixups.iter() {
            let target = self.generator.labels[usize::from(fixup.label.0)];
            let distance = (target as i32 - fixup.at as i32) * 4;
            let place = &mut self.image.code[fixup.at as usize];
            if !fixup.is_branch {
                *place = jump(Register::ZERO, distance);
                continue;
            }
            match branch(Condition::EQUAL, Register::ZERO, Register::ZERO, distance) {
                // Lo demás ya estaba puesto.
                Some(distance) => *place |= distance,
                None => self.needed.is_far = true,
            }
        }
    }

    fn copy(&mut self, to: Register, from: Register) -> Outcome<()> {
        if to == from {
            return Ok(());
        }
        self.emit(alu_number(Alu::ADD, false, to, from, 0))
    }

    fn constant(&mut self, to: Register, value: i64) -> Outcome<()> {
        if is_short(value) {
            return self.emit(alu_number(
                Alu::ADD,
                false,
                to,
                Register::ZERO,
                value as i32,
            ));
        }
        // Los 12 de abajo se suman con signo: los de arriba lo compensan.
        let low = (value << 52 >> 52) as i32;
        if let Ok(value) = i32::try_from(value) {
            self.emit(load_upper(to, value.wrapping_sub(low)))?;
            if low != 0 {
                self.emit(alu_number(Alu::ADD, true, to, to, low))?;
            }
            return Ok(());
        }
        self.constant(to, value.wrapping_sub(low.into()) >> 12)?;
        self.emit(alu_number(Alu::SLL, false, to, to, 12))?;
        if low != 0 {
            self.emit(alu_number(Alu::ADD, false, to, to, low))?;
        }
        Ok(())
    }

    fn move_stack(&mut self, distance: i64) -> Outcome<()> {
        if distance == 0 {
            return Ok(());
        }
        self.add_to(Register::STACK, Register::STACK, distance)
    }

    fn add_to(&mut self, to: Register, from: Register, distance: i64) -> Outcome<()> {
        if is_short(distance) {
            return self.emit(alu_number(Alu::ADD, false, to, from, distance as i32));
        }
        self.constant(Register::SCRATCH, distance)?;
        self.emit(alu(Alu::ADD, false, to, from, Register::SCRATCH))
    }

    fn stack_place(&mut self, offset: u32) -> Outcome<Place> {
        if is_short(offset.into()) {
            return Ok(Place {
                base: Register::STACK,
                offset: offset as i32,
            });
        }
        self.add_to(Register::SCRATCH, Register::STACK, offset.into())?;
        Ok(Place {
            base: Register::SCRATCH,
            offset: 0,
        })
    }

    fn store_slot(&mut self, from: Register, offset: u32, width: u32) -> Outcome<()> {
        let Place { base, offset } = self.stack_place(offset)?;
        self.emit(store(width, from, base, offset))
    }

    fn load_slot(&mut self, to: Register, offset: u32, width: u32) -> Outcome<()> {
        let Place { base, offset } = self.stack_place(offset)?;
        self.emit(load(width, to, base, offset))
    }

    /// El `funct3` con el que se lee.
    fn width(&self, of: TypeId) -> u32 {
        match self.types.get(of) {
            Type::Integer(Integer { size: 4, .. }) => 2,
            Type::Integer(Integer { size: 8, .. }) => 3,
            Type::Integer(Integer { size, is_signed }) => {
                size.trailing_zeros() + if is_signed { 0 } else { 4 }
            }
            _ => 3,
        }
    }

    fn slot(&mut self) -> usize {
        // Los primeros guardan los temporales durante una llamada.
        let slot = TEMPORARIES.len() + self.extra_slots;
        self.extra_slots += 1;
        self.needed.slots = self.needed.slots.max(slot + 1);
        slot
    }

    fn save(&mut self, from: Register, slot: usize) -> Outcome<()> {
        self.store_slot(from, slot as u32 * 8, 3)
    }

    fn restore(&mut self, to: Register, slot: usize) -> Outcome<()> {
        self.load_slot(to, slot as u32 * 8, 3)
    }

    fn statement(&mut self, mut node: NodeId) -> Outcome<()> {
        while let NodeKind::Sequence(item, rest) = self.body.get(node).kind {
            self.statement(item)?;
            node = rest;
        }
        match self.body.get(node).kind {
            NodeKind::Expression(value) => {
                self.mark_node(node)?;
                self.discard(value, 0)
            }
            NodeKind::Clear(variable) => {
                self.mark_node(node)?;
                self.clear(variable)
            }
            NodeKind::If(..) => self.choice(node),
            NodeKind::Loop(condition, body, step) => {
                let (top, next) = (self.label()?, self.label()?);
                let (test, exit) = (self.label()?, self.label()?);
                let is_endless = condition == NodeId::NOTHING;
                if !is_endless {
                    self.mark_node(condition)?;
                    self.jump(test)?;
                }
                self.bind(top)?;
                self.inside(body, next, exit)?;
                self.bind(next)?;
                self.statement(step)?;
                self.bind(test)?;
                if is_endless {
                    self.jump(top)?;
                } else {
                    self.mark_node(condition)?;
                    self.jump_if(condition, true, top, 0)?;
                }
                self.bind(exit)
            }
            NodeKind::LoopOnce(body, condition) => {
                let (top, next, exit) = (self.label()?, self.label()?, self.label()?);
                self.bind(top)?;
                self.inside(body, next, exit)?;
                self.bind(next)?;
                self.mark_node(condition)?;
                self.jump_if(condition, true, top, 0)?;
                self.bind(exit)
            }
            NodeKind::Switch(value, body, index) => {
                self.mark_node(node)?;
                let register = self.operand(value, 0)?;
                let exit = self.label()?;
                let mut otherwise = exit;
                for (label, case) in self.body.cases.iter().enumerate() {
                    let label = Label(label as u16);
                    match case.value {
                        _ if case.switch != index => {}
                        None => otherwise = label,
                        Some(0) => {
                            self.branch(Condition::EQUAL, register, Register::ZERO, label)?;
                        }
                        Some(value) => {
                            self.constant(TEMPORARIES[1], value)?;
                            self.branch(Condition::EQUAL, register, TEMPORARIES[1], label)?;
                        }
                    }
                }
                self.jump(otherwise)?;
                let outer = self.exit.replace(exit);
                self.statement(body)?;
                self.exit = outer;
                self.bind(exit)
            }
            NodeKind::Case(index) => self.bind(Label(index)),
            NodeKind::Break => self.leave(node, self.exit),
            NodeKind::Continue => self.leave(node, self.next),
            NodeKind::Return(value) => {
                self.mark_node(node)?;
                if value != NodeId::NOTHING {
                    self.value(value, 0, Register::argument(0))?;
                } else if self.body.is_main {
                    self.constant(Register::argument(0), 0)?;
                }
                self.jump(self.epilogue)
            }
            _ => Ok(()),
        }
    }

    fn leave(&mut self, node: NodeId, label: Option<Label>) -> Outcome<()> {
        self.mark_node(node)?;
        // El que lee ya ha visto que hay de dónde salir.
        label.map_or(Ok(()), |label| self.jump(label))
    }

    fn inside(&mut self, body: NodeId, next: Label, exit: Label) -> Outcome<()> {
        let outer = (self.next.replace(next), self.exit.replace(exit));
        self.statement(body)?;
        (self.next, self.exit) = outer;
        Ok(())
    }

    fn choice(&mut self, mut node: NodeId) -> Outcome<()> {
        let exit = self.label()?;
        while let NodeKind::If(condition, yes, rest) = self.body.get(node).kind {
            self.mark_node(node)?;
            let otherwise = self.label()?;
            self.jump_if(condition, false, otherwise, 0)?;
            self.statement(yes)?;
            if rest != NodeId::NOTHING {
                self.jump(exit)?;
            }
            self.bind(otherwise)?;
            node = rest;
        }
        self.statement(node)?;
        self.bind(exit)
    }

    fn clear(&mut self, variable: u16) -> Outcome<()> {
        let index = usize::from(variable);
        let size = self.types.size(self.body.variables[index].of);
        let words = size.div_ceil(8) as u32;
        let Home::Memory(offset) = self.generator.homes[index] else {
            return Ok(());
        };
        if words <= 8 {
            for word in 0..words {
                self.store_slot(Register::ZERO, offset + word * 8, 3)?;
            }
            return Ok(());
        }
        let [at, end, ..] = TEMPORARIES;
        self.add_to(at, Register::STACK, offset.into())?;
        self.add_to(end, at, i64::from(words) * 8)?;
        self.emit(store(3, Register::ZERO, at, 0))?;
        self.emit(alu_number(Alu::ADD, false, at, at, 8))?;
        if let Some(back) = branch(Condition::NOT_EQUAL, at, end, -8) {
            self.emit(back)?;
        }
        Ok(())
    }

    /// Hace lo que haga, sin querer el resultado.
    fn discard(&mut self, node: NodeId, depth: usize) -> Outcome<()> {
        match self.body.get(node).kind {
            NodeKind::Nothing | NodeKind::Number(_) | NodeKind::Variable(_) => Ok(()),
            NodeKind::Before(_, assign) => self.discard(assign, depth),
            NodeKind::Comma(left, right) => {
                self.discard(left, depth)?;
                self.discard(right, depth)
            }
            NodeKind::Conditional(condition, yes, no) => {
                let (otherwise, exit) = (self.label()?, self.label()?);
                self.jump_if(condition, false, otherwise, depth)?;
                self.discard(yes, depth)?;
                self.jump(exit)?;
                self.bind(otherwise)?;
                self.discard(no, depth)?;
                self.bind(exit)
            }
            NodeKind::Assign(target, value) => match self.home(target) {
                Some(home) => self.value(value, depth, home),
                None => self.value(node, depth, TEMPORARIES[depth]),
            },
            _ => self.value(node, depth, TEMPORARIES[depth]),
        }
    }

    /// El registro en el que vive, si es una variable que vive en uno.
    fn home(&self, node: NodeId) -> Option<Register> {
        match self.body.get(node).kind {
            NodeKind::Variable(index) => match self.generator.homes[usize::from(index)] {
                Home::Register(register) => Some(register),
                _ => None,
            },
            _ => None,
        }
    }

    /// Lo que ya está en un registro y no hay que calcular.
    fn ready(&self, node: NodeId) -> Option<Register> {
        match self.body.get(node).kind {
            NodeKind::Number(0) => Some(Register::ZERO),
            NodeKind::Held(pointer) => match self.kept(pointer) {
                Some(Kept::Register(register)) => Some(register),
                _ => None,
            },
            NodeKind::Convert(value) if self.is_same(node, value) => self.ready(value),
            _ => self.home(node),
        }
    }

    fn kept(&self, pointer: NodeId) -> Option<Kept> {
        let mut held = self.generator.held.iter().rev();
        held.find(|(node, _)| *node == pointer)
            .map(|(_, kept)| *kept)
    }

    /// Deja el valor en algún registro, y dice en cuál.
    fn operand(&mut self, node: NodeId, depth: usize) -> Outcome<Register> {
        if let Some(register) = self.ready(node) {
            return Ok(register);
        }
        let register = TEMPORARIES[depth];
        self.value(node, depth, register)?;
        Ok(register)
    }

    /// Dos valores a la vez.
    fn operands(
        &mut self,
        left: NodeId,
        right: NodeId,
        depth: usize,
    ) -> Outcome<(Register, Register)> {
        if let Some(left) = self.ready(left) {
            return Ok((left, self.operand(right, depth)?));
        }
        if depth < LAST || self.ready(right).is_some() {
            let left = self.operand(left, depth)?;
            let right = self.operand(right, (depth + 1).min(LAST))?;
            return Ok((left, right));
        }
        // No quedan temporales: el primero espera en la pila.
        let slot = self.slot();
        self.value(left, depth, TEMPORARIES[depth])?;
        self.save(TEMPORARIES[depth], slot)?;
        let right = self.operand(right, depth)?;
        self.restore(Register::SCRATCH, slot)?;
        self.extra_slots -= 1;
        Ok((Register::SCRATCH, right))
    }

    /// Calcula el valor en `target`, que se escribe lo último.
    fn value(&mut self, node: NodeId, depth: usize, target: Register) -> Outcome<()> {
        if let Some(register) = self.ready(node) {
            return self.copy(target, register);
        }
        let of = self.body.get(node).of;
        match self.body.get(node).kind {
            NodeKind::Number(value) => self.constant(target, value),
            NodeKind::Variable(index) => match self.generator.homes[usize::from(index)] {
                Home::Memory(offset) => self.load_slot(target, offset, self.width(of)),
                _ => Ok(()),
            },
            NodeKind::VariableAddress(index, offset) => {
                let start = self.variable_offset(index);
                self.add_to(target, Register::STACK, start + i64::from(offset))
            }
            NodeKind::RestArguments => {
                let start = self.rest as usize + self.body.parameters * 8;
                self.add_to(target, Register::STACK, start as i64)
            }
            NodeKind::Deref(pointer) => {
                let Place { base, offset } = self.place(pointer, depth)?;
                self.emit(load(self.width(of), target, base, offset))
            }
            NodeKind::Held(pointer) => match self.kept(pointer) {
                Some(Kept::Slot(slot)) => self.restore(target, slot),
                _ => Ok(()),
            },
            NodeKind::Binary(operation, left, right) => {
                self.binary(operation, left, right, of, depth, target)
            }
            NodeKind::Convert(value) => self.convert(value, of, depth, target),
            NodeKind::And(..) | NodeKind::Or(..) => {
                let (otherwise, exit) = (self.label()?, self.label()?);
                self.jump_if(node, false, otherwise, depth)?;
                self.constant(target, 1)?;
                self.jump(exit)?;
                self.bind(otherwise)?;
                self.constant(target, 0)?;
                self.bind(exit)
            }
            NodeKind::Conditional(..) if of == TypeId::VOID => self.discard(node, depth),
            NodeKind::Conditional(condition, yes, no) => {
                let (otherwise, exit) = (self.label()?, self.label()?);
                self.jump_if(condition, false, otherwise, depth)?;
                self.value(yes, depth, target)?;
                self.jump(exit)?;
                self.bind(otherwise)?;
                self.value(no, depth, target)?;
                self.bind(exit)
            }
            NodeKind::Comma(left, right) => {
                self.discard(left, depth)?;
                self.value(right, depth, target)
            }
            NodeKind::Assign(place, value) => self.assign(place, value, depth, target),
            NodeKind::Update(pointer, value) => self.update(pointer, value, false, depth, target),
            NodeKind::UpdateAfter(pointer, value) => {
                self.update(pointer, value, true, depth, target)
            }
            NodeKind::Before(place, assign) => {
                let old = TEMPORARIES[depth];
                self.value(place, depth, old)?;
                if depth < LAST {
                    self.discard(assign, depth + 1)?;
                    return self.copy(target, old);
                }
                let slot = self.slot();
                self.save(old, slot)?;
                self.discard(assign, depth)?;
                self.restore(target, slot)?;
                self.extra_slots -= 1;
                Ok(())
            }
            NodeKind::Call(function, arguments) => {
                self.pass(arguments, depth, Register::argument)?;
                self.image.call(function)?;
                self.recover(depth)?;
                if of != TypeId::VOID {
                    self.copy(target, Register::argument(0))?;
                }
                Ok(())
            }
            NodeKind::SystemCall(arguments) => {
                // El primero dice cuál es, y va aparte.
                self.pass(arguments, depth, |index| {
                    Register::argument(if index == 0 { 7 } else { index - 1 })
                })?;
                self.emit(SYSTEM_CALL)?;
                self.recover(depth)?;
                self.copy(target, Register::argument(0))
            }
            _ => Ok(()),
        }
    }

    fn variable_offset(&self, index: u16) -> i64 {
        match self.generator.homes[usize::from(index)] {
            Home::Memory(offset) => offset.into(),
            _ => 0,
        }
    }

    /// Una dirección. Lo que tarda en calcularse queda en el temporal `depth`.
    fn place(&mut self, pointer: NodeId, depth: usize) -> Outcome<Place> {
        let node = self.body.get(pointer);
        match node.kind {
            NodeKind::VariableAddress(index, offset) => {
                let offset = self.variable_offset(index) + i64::from(offset);
                if is_short(offset) {
                    return Ok(Place {
                        base: Register::STACK,
                        offset: offset as i32,
                    });
                }
            }
            NodeKind::Number(address) => {
                if let Ok(address) = i32::try_from(address) {
                    let low = address << 20 >> 20;
                    let base = TEMPORARIES[depth];
                    self.emit(load_upper(base, address.wrapping_sub(low)))?;
                    return Ok(Place { base, offset: low });
                }
            }
            NodeKind::Binary(Operation::Add, base, offset) => {
                if let NodeKind::Number(offset) = self.body.get(offset).kind
                    && is_short(offset)
                {
                    return Ok(Place {
                        base: self.operand(base, depth)?,
                        offset: offset as i32,
                    });
                }
            }
            _ => {}
        }
        Ok(Place {
            base: self.operand(pointer, depth)?,
            offset: 0,
        })
    }

    fn assign(
        &mut self,
        place: NodeId,
        value: NodeId,
        depth: usize,
        target: Register,
    ) -> Outcome<()> {
        let width = self.width(self.body.get(place).of) & 3;
        if let Some(home) = self.home(place) {
            self.value(value, depth, home)?;
            return self.copy(target, home);
        }
        let pointer = match self.body.get(place).kind {
            NodeKind::Variable(index) => {
                let register = self.operand(value, depth)?;
                let offset = self.variable_offset(index) as u32;
                self.store_slot(register, offset, width)?;
                return self.copy(target, register);
            }
            NodeKind::Deref(pointer) => pointer,
            _ => return Ok(()),
        };
        let (Place { base, offset }, register) = if depth < LAST {
            let place = self.place(pointer, depth)?;
            // Si la dirección no gasta su temporal, queda libre.
            let next = if place.base == TEMPORARIES[depth] {
                depth + 1
            } else {
                depth
            };
            (place, self.operand(value, next)?)
        } else {
            let (base, register) = self.operands(pointer, value, depth)?;
            (Place { base, offset: 0 }, register)
        };
        self.emit(store(width, register, base, offset))?;
        self.copy(target, register)
    }

    fn update(
        &mut self,
        pointer: NodeId,
        value: NodeId,
        is_after: bool,
        depth: usize,
        target: Register,
    ) -> Outcome<()> {
        let of = self.types.target(self.body.get(pointer).of);
        let width = of.map_or(3, |of| self.width(of));
        if depth + 2 <= LAST {
            let Place { base, offset } = self.place(pointer, depth)?;
            let old = TEMPORARIES[depth + 1];
            self.emit(load(width, old, base, offset))?;
            self.generator.held.push((pointer, Kept::Register(old)))?;
            let new = self.operand(value, depth + 2)?;
            self.emit(store(width & 3, new, base, offset))?;
            self.release();
            return self.copy(target, if is_after { old } else { new });
        }
        let (address, old) = (self.slot(), self.slot());
        let register = TEMPORARIES[depth];
        self.value(pointer, depth, register)?;
        self.save(register, address)?;
        self.emit(load(width, register, register, 0))?;
        self.save(register, old)?;
        self.generator.held.push((pointer, Kept::Slot(old)))?;
        let new = self.operand(value, depth)?;
        self.release();
        self.restore(Register::SCRATCH, address)?;
        self.emit(store(width & 3, new, Register::SCRATCH, 0))?;
        if is_after {
            self.restore(target, old)?;
        } else {
            self.copy(target, new)?;
        }
        self.extra_slots -= 2;
        Ok(())
    }

    fn release(&mut self) {
        let held = self.generator.held.len();
        self.generator.held.truncate(held.saturating_sub(1));
    }

    /// Prepara los argumentos y guarda los temporales que estén en uso.
    fn pass(
        &mut self,
        first: NodeId,
        depth: usize,
        place: impl Fn(usize) -> Register,
    ) -> Outcome<()> {
        let body = self.body;
        let arguments = || {
            let mut node = first;
            core::iter::from_fn(move || match body.get(node).kind {
                NodeKind::Argument(value, rest) => {
                    node = rest;
                    Some(value)
                }
                _ => None,
            })
        };
        let count = arguments().count();
        if depth + count <= TEMPORARIES.len() {
            let mut registers = [Register::ZERO; 8];
            for (index, value) in arguments().enumerate() {
                registers[index] = self.operand(value, depth + index)?;
            }
            self.keep(depth)?;
            for (index, register) in registers.iter().take(count).enumerate() {
                self.copy(place(index), *register)?;
            }
            return Ok(());
        }
        let mut slots = [0; 8];
        for (index, value) in arguments().enumerate() {
            let register = self.operand(value, depth)?;
            slots[index] = self.slot();
            self.save(register, slots[index])?;
        }
        self.keep(depth)?;
        for (index, slot) in slots.iter().take(count).enumerate() {
            self.restore(place(index), *slot)?;
        }
        self.extra_slots -= count;
        Ok(())
    }

    fn keep(&mut self, depth: usize) -> Outcome<()> {
        self.needed.calls = true;
        self.needed.slots = self.needed.slots.max(depth);
        for (slot, register) in TEMPORARIES.iter().take(depth).enumerate() {
            self.save(*register, slot)?;
        }
        Ok(())
    }

    fn recover(&mut self, depth: usize) -> Outcome<()> {
        for (slot, register) in TEMPORARIES.iter().take(depth).enumerate() {
            self.restore(*register, slot)?;
        }
        Ok(())
    }

    /// Convertirlo no cambia nada de lo que hay en el registro.
    fn is_same(&self, node: NodeId, value: NodeId) -> bool {
        let from = self.types.get(self.body.get(value).of);
        let (Type::Integer(from), Type::Integer(to)) =
            (from, self.types.get(self.body.get(node).of))
        else {
            let to = self.types.size(self.body.get(node).of);
            // Entre punteros, o entre punteros y `long`. Lo demás se calcula como `long`.
            return to == 8 && self.body.get(value).of != TypeId::UNSIGNED;
        };
        match to.size {
            8 => from.size != 4 || from.is_signed,
            4 => from.size <= 4,
            _ => from == to || (from.size < to.size && (!from.is_signed || to.is_signed)),
        }
    }

    fn convert(
        &mut self,
        value: NodeId,
        to: TypeId,
        depth: usize,
        target: Register,
    ) -> Outcome<()> {
        let to = match self.types.integer(to) {
            Some(integer) => integer,
            None => Integer {
                size: 8,
                is_signed: false,
            },
        };
        let from = self.body.get(value).of;
        let register = self.operand(value, depth)?;
        let shift = 64 - i32::from(to.size) * 8;
        match (to.size, to.is_signed) {
            (8, _) if from == TypeId::UNSIGNED => {
                self.emit(alu_number(Alu::SLL, false, target, register, 32))?;
                self.emit(alu_number(Alu::SRL, false, target, target, 32))
            }
            (8, _) => self.copy(target, register),
            (4, _) if self.types.size(from) == 8 => {
                self.emit(alu_number(Alu::ADD, true, target, register, 0))
            }
            (4, _) => self.copy(target, register),
            (1, false) => self.emit(alu_number(Alu::AND, false, target, register, 0xff)),
            (_, is_signed) => {
                let back = if is_signed { Alu::SRA } else { Alu::SRL };
                self.emit(alu_number(Alu::SLL, false, target, register, shift))?;
                self.emit(alu_number(back, false, target, target, shift))
            }
        }
    }

    /// Los punteros se comparan sin signo.
    fn is_signed(&self, of: TypeId) -> bool {
        let integer = self.types.integer(of);
        integer.is_some_and(|integer| integer.is_signed)
    }

    fn binary(
        &mut self,
        operation: Operation,
        left: NodeId,
        right: NodeId,
        of: TypeId,
        depth: usize,
        target: Register,
    ) -> Outcome<()> {
        let is_symmetric = matches!(
            operation,
            Operation::Add
                | Operation::Multiply
                | Operation::And
                | Operation::Or
                | Operation::Xor
                | Operation::Equal
                | Operation::NotEqual
        );
        let is_number = |node: NodeId| matches!(self.body.get(node).kind, NodeKind::Number(_));
        let (left, right) = if is_symmetric && is_number(left) {
            (right, left)
        } else {
            (left, right)
        };
        let operand_type = self.body.get(left).of;
        let is_signed = self.is_signed(operand_type);
        let narrow = self.types.size(operand_type) == 4;
        if let NodeKind::Number(number) = self.body.get(right).kind
            && let Some((alu, number)) = short_form(operation, number, is_signed, narrow)
        {
            let register = self.operand(left, depth)?;
            let narrow =
                narrow && ![Alu::AND, Alu::OR, Alu::XOR, Alu::SLT, Alu::SLTU].contains(&alu);
            self.emit(alu_number(alu, narrow, target, register, number))?;
            return match operation {
                Operation::Equal => self.is_zero(target, target),
                Operation::NotEqual => self.is_not_zero(target, target),
                _ => Ok(()),
            };
        }
        let (a, b) = self.operands(left, right, depth)?;
        let less = if is_signed { Alu::SLT } else { Alu::SLTU };
        let operation = match operation {
            Operation::Add => Alu::ADD,
            Operation::Subtract => Alu::SUB,
            Operation::Multiply => Alu::MUL,
            Operation::Divide if is_signed => Alu::DIV,
            Operation::Divide => Alu::DIVU,
            Operation::Remainder if is_signed => Alu::REM,
            Operation::Remainder => Alu::REMU,
            Operation::ShiftLeft => Alu::SLL,
            Operation::ShiftRight if is_signed => Alu::SRA,
            Operation::ShiftRight => Alu::SRL,
            Operation::And => return self.emit(alu(Alu::AND, false, target, a, b)),
            Operation::Or => return self.emit(alu(Alu::OR, false, target, a, b)),
            Operation::Xor => return self.emit(alu(Alu::XOR, false, target, a, b)),
            Operation::Less => return self.emit(alu(less, false, target, a, b)),
            Operation::LessEqual => {
                self.emit(alu(less, false, target, b, a))?;
                return self.emit(alu_number(Alu::XOR, false, target, target, 1));
            }
            Operation::Equal | Operation::NotEqual => {
                self.emit(alu(Alu::XOR, false, target, a, b))?;
                return if operation == Operation::Equal {
                    self.is_zero(target, target)
                } else {
                    self.is_not_zero(target, target)
                };
            }
        };
        let narrow = self.types.size(of) == 4;
        self.emit(alu(operation, narrow, target, a, b))
    }

    fn is_zero(&mut self, target: Register, register: Register) -> Outcome<()> {
        self.emit(alu_number(Alu::SLTU, false, target, register, 1))
    }

    fn is_not_zero(&mut self, target: Register, register: Register) -> Outcome<()> {
        self.emit(alu(Alu::SLTU, false, target, Register::ZERO, register))
    }

    /// Salta si es cierto, o si es falso con `truth` a falso.
    fn jump_if(&mut self, node: NodeId, truth: bool, label: Label, depth: usize) -> Outcome<()> {
        match self.body.get(node).kind {
            NodeKind::Number(value) => {
                if (value != 0) == truth {
                    self.jump(label)?;
                }
                Ok(())
            }
            NodeKind::And(left, right) if truth => {
                let skip = self.label()?;
                self.jump_if(left, false, skip, depth)?;
                self.jump_if(right, true, label, depth)?;
                self.bind(skip)
            }
            NodeKind::Or(left, right) if !truth => {
                let skip = self.label()?;
                self.jump_if(left, true, skip, depth)?;
                self.jump_if(right, false, label, depth)?;
                self.bind(skip)
            }
            NodeKind::And(left, right) | NodeKind::Or(left, right) => {
                self.jump_if(left, truth, label, depth)?;
                self.jump_if(right, truth, label, depth)
            }
            NodeKind::Binary(operation @ (Operation::Equal | Operation::NotEqual), left, right)
                if matches!(self.body.get(right).kind, NodeKind::Number(0))
                    && self.is_question(left) =>
            {
                self.jump_if(
                    left,
                    truth == (operation == Operation::NotEqual),
                    label,
                    depth,
                )
            }
            NodeKind::Binary(operation, left, right) if is_comparison(operation) => {
                let less = if self.is_signed(self.body.get(left).of) {
                    Condition::LESS
                } else {
                    Condition::LESS_UNSIGNED
                };
                let (a, b) = self.operands(left, right, depth)?;
                let (condition, a, b) = match operation {
                    Operation::Equal => (Condition::EQUAL, a, b),
                    Operation::NotEqual => (Condition::NOT_EQUAL, a, b),
                    Operation::Less => (less, a, b),
                    // `a <= b` es que no `b < a`.
                    _ => (less.opposite(), b, a),
                };
                let condition = if truth {
                    condition
                } else {
                    condition.opposite()
                };
                self.branch(condition, a, b, label)
            }
            _ => {
                let register = self.operand(node, depth)?;
                let condition = if truth {
                    Condition::NOT_EQUAL
                } else {
                    Condition::EQUAL
                };
                self.branch(condition, register, Register::ZERO, label)
            }
        }
    }

    /// Solo puede valer cero o uno.
    fn is_question(&self, node: NodeId) -> bool {
        match self.body.get(node).kind {
            NodeKind::And(..) | NodeKind::Or(..) => true,
            NodeKind::Binary(operation, ..) => is_comparison(operation),
            _ => false,
        }
    }
}

fn is_comparison(operation: Operation) -> bool {
    matches!(
        operation,
        Operation::Equal | Operation::NotEqual | Operation::Less | Operation::LessEqual
    )
}

/// La misma operación con el número dentro de la instrucción, si se puede. Para comparar si son
/// iguales, deja cero cuando lo son.
fn short_form(
    operation: Operation,
    number: i64,
    is_signed: bool,
    narrow: bool,
) -> Option<(Alu, i32)> {
    let bits = if narrow { 32 } else { 64 };
    let unsigned = if narrow {
        u64::from(number as u32)
    } else {
        number as u64
    };
    let power = unsigned
        .is_power_of_two()
        .then(|| i64::from(unsigned.trailing_zeros()));
    let less = if is_signed { Alu::SLT } else { Alu::SLTU };
    let (alu, number) = match operation {
        Operation::Add => (Alu::ADD, number),
        Operation::Subtract => (Alu::ADD, number.wrapping_neg()),
        Operation::And => (Alu::AND, number),
        Operation::Or => (Alu::OR, number),
        Operation::Xor | Operation::Equal | Operation::NotEqual => (Alu::XOR, number),
        Operation::Multiply => (Alu::SLL, power?),
        Operation::Divide if !is_signed => (Alu::SRL, power?),
        Operation::Remainder if !is_signed => {
            power?;
            (Alu::AND, unsigned.wrapping_sub(1) as i64)
        }
        Operation::ShiftLeft => (Alu::SLL, number & (bits - 1)),
        Operation::ShiftRight => {
            let shift = if is_signed { Alu::SRA } else { Alu::SRL };
            (shift, number & (bits - 1))
        }
        Operation::Less => (less, number),
        // `a <= 7` es `a < 8`, salvo que el 8 dé la vuelta.
        Operation::LessEqual if number != -1 && number != i64::MAX => (less, number + 1),
        _ => return None,
    };
    is_short(number).then_some((alu, number as i32))
}
