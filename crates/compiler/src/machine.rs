//! Las instrucciones de RV64IM que se usan, y cómo se escriben.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Register(pub u8);

impl Register {
    pub const ZERO: Register = Register(0);
    /// A dónde volver.
    pub const RETURN: Register = Register(1);
    pub const STACK: Register = Register(2);
    /// Para apaños de una o dos instrucciones: nunca guarda un valor.
    pub const SCRATCH: Register = Register(31);

    pub const fn argument(index: usize) -> Register {
        Register(10 + index as u8)
    }
}

/// Para lo que se está calculando.
pub(crate) const TEMPORARIES: [Register; 6] = [
    Register(5),
    Register(6),
    Register(7),
    Register(28),
    Register(29),
    Register(30),
];

/// Quien los usa los deja como estaban: para las variables.
pub(crate) const SAVED: [Register; 12] = [
    Register(8),
    Register(9),
    Register(18),
    Register(19),
    Register(20),
    Register(21),
    Register(22),
    Register(23),
    Register(24),
    Register(25),
    Register(26),
    Register(27),
];

/// Entre registros: código, `funct3` y `funct7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Alu(u32, u32);

impl Alu {
    pub const ADD: Alu = Alu(0, 0);
    pub const SUB: Alu = Alu(0, 0x20);
    pub const SLL: Alu = Alu(1, 0);
    pub const SLT: Alu = Alu(2, 0);
    pub const SLTU: Alu = Alu(3, 0);
    pub const XOR: Alu = Alu(4, 0);
    pub const SRL: Alu = Alu(5, 0);
    pub const SRA: Alu = Alu(5, 0x20);
    pub const OR: Alu = Alu(6, 0);
    pub const AND: Alu = Alu(7, 0);
    pub const MUL: Alu = Alu(0, 1);
    pub const DIV: Alu = Alu(4, 1);
    pub const DIVU: Alu = Alu(5, 1);
    pub const REM: Alu = Alu(6, 1);
    pub const REMU: Alu = Alu(7, 1);

    fn is_shift(self) -> bool {
        self.0 & 3 == 1 && self.1 != 1
    }
}

/// Con `narrow`, en 32 bits.
pub(crate) fn alu(
    operation: Alu,
    narrow: bool,
    to: Register,
    left: Register,
    right: Register,
) -> u32 {
    let Alu(funct3, funct7) = operation;
    let code = if narrow { 0x3b } else { 0x33 };
    funct7 << 25 | field(right, 20) | field(left, 15) | funct3 << 12 | field(to, 7) | code
}

/// Con un número de 12 bits con signo, o lo que se desplaza.
pub(crate) fn alu_number(
    operation: Alu,
    narrow: bool,
    to: Register,
    left: Register,
    number: i32,
) -> u32 {
    let Alu(funct3, funct7) = operation;
    let code = if narrow { 0x1b } else { 0x13 };
    let high = if operation.is_shift() {
        funct7 << 25
    } else {
        0
    };
    high | (number as u32 & 0xfff) << 20 | field(left, 15) | funct3 << 12 | field(to, 7) | code
}

/// Carga los 20 bits de arriba.
pub(crate) fn load_upper(to: Register, value: i32) -> u32 {
    value as u32 & 0xffff_f000 | field(to, 7) | 0x37
}

/// `width` es el `funct3`: el logaritmo del tamaño, más 4 si es sin signo.
pub(crate) fn load(width: u32, to: Register, base: Register, offset: i32) -> u32 {
    (offset as u32 & 0xfff) << 20 | field(base, 15) | width << 12 | field(to, 7) | 0x03
}

pub(crate) fn store(width: u32, from: Register, base: Register, offset: i32) -> u32 {
    let offset = offset as u32;
    (offset >> 5 & 0x7f) << 25
        | field(from, 20)
        | field(base, 15)
        | width << 12
        | (offset & 0x1f) << 7
        | 0x23
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Condition(u32);

impl Condition {
    pub const EQUAL: Condition = Condition(0);
    pub const NOT_EQUAL: Condition = Condition(1);
    pub const LESS: Condition = Condition(4);
    pub const LESS_UNSIGNED: Condition = Condition(6);

    pub fn opposite(self) -> Condition {
        Condition(self.0 ^ 1)
    }
}

/// Hasta 4 KiB hacia los dos lados. `None` si está más lejos.
pub(crate) fn branch(
    condition: Condition,
    left: Register,
    right: Register,
    distance: i32,
) -> Option<u32> {
    let place = distance as u32;
    (-4096..4096).contains(&distance).then_some(
        (place >> 12 & 1) << 31
            | (place >> 5 & 0x3f) << 25
            | field(right, 20)
            | field(left, 15)
            | condition.0 << 12
            | (place >> 1 & 0xf) << 8
            | (place >> 11 & 1) << 7
            | 0x63,
    )
}

/// Hasta 1 MiB: más de lo que puede medir un programa entero.
pub(crate) fn jump(link: Register, distance: i32) -> u32 {
    let place = distance as u32;
    (place >> 20 & 1) << 31
        | (place >> 1 & 0x3ff) << 21
        | (place >> 11 & 1) << 20
        | (place >> 12 & 0xff) << 12
        | field(link, 7)
        | 0x6f
}

pub(crate) const RETURN: u32 = 0x0000_8067;
pub(crate) const SYSTEM_CALL: u32 = 0x73;

fn field(register: Register, shift: u32) -> u32 {
    u32::from(register.0) << shift
}

/// Cabe en el número de una instrucción.
pub(crate) fn is_short(number: i64) -> bool {
    (-2048..2048).contains(&number)
}
