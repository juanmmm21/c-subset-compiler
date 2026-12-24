//! Los tipos. Cada uno distinto está una sola vez en la tabla, así que se comparan por su número.

use crate::arena::{Arena, Full, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TypeId(u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Integer {
    pub size: u8,
    pub is_signed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Type {
    Void,
    Integer(Integer),
    Pointer(TypeId),
    Array(TypeId, u32),
    Struct(u16),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Struct<'a> {
    pub name: Option<&'a str>,
    pub size: u32,
    pub align: u32,
    /// Declarada, pero aún sin decir qué lleva.
    pub is_complete: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Field<'a> {
    pub owner: u16,
    pub name: Text<'a>,
    pub kind: TypeId,
    pub offset: u32,
}

const fn integer(size: u8, is_signed: bool) -> Type {
    Type::Integer(Integer { size, is_signed })
}

/// Los que están siempre, en su sitio de la tabla.
const BASIC: [Type; 10] = [
    Type::Void,
    integer(1, false),
    integer(1, true),
    integer(2, true),
    integer(2, false),
    integer(4, true),
    integer(4, false),
    integer(8, true),
    integer(8, false),
    Type::Pointer(TypeId::VOID),
];

impl TypeId {
    pub const VOID: TypeId = TypeId(0);
    /// Sin signo, como en el C de RISC-V.
    pub const CHAR: TypeId = TypeId(1);
    pub const SIGNED_CHAR: TypeId = TypeId(2);
    pub const SHORT: TypeId = TypeId(3);
    pub const UNSIGNED_SHORT: TypeId = TypeId(4);
    pub const INT: TypeId = TypeId(5);
    pub const UNSIGNED: TypeId = TypeId(6);
    pub const LONG: TypeId = TypeId(7);
    pub const UNSIGNED_LONG: TypeId = TypeId(8);
}

pub(crate) struct Types<'a> {
    table: Arena<Type, 512>,
    pub structs: Arena<Struct<'a>, 64>,
    pub fields: Arena<Field<'a>, 512>,
}

impl<'a> Types<'a> {
    pub const fn new() -> Types<'a> {
        Types {
            table: Arena::new(Type::Void),
            structs: Arena::new(Struct {
                name: None,
                size: 0,
                align: 0,
                is_complete: false,
            }),
            fields: Arena::new(Field {
                owner: 0,
                name: Text::NONE,
                kind: TypeId::VOID,
                offset: 0,
            }),
        }
    }

    pub fn start(&mut self) -> Result<(), Full> {
        self.table.clear();
        self.structs.clear();
        self.fields.clear();
        for kind in BASIC {
            self.table.push(kind)?;
        }
        Ok(())
    }

    pub fn get(&self, id: TypeId) -> Type {
        self.table[usize::from(id.0)]
    }

    pub fn find(&mut self, kind: Type) -> Result<TypeId, Full> {
        let known = self.table.iter().position(|each| *each == kind);
        let position = match known {
            Some(position) => position,
            None => self.table.push(kind)?,
        };
        Ok(TypeId(position as u16))
    }

    pub fn pointer_to(&mut self, target: TypeId) -> Result<TypeId, Full> {
        self.find(Type::Pointer(target))
    }

    /// Cero si no se sabe o no ocupa.
    pub fn size(&self, id: TypeId) -> u64 {
        match self.get(id) {
            Type::Void => 0,
            Type::Integer(integer) => u64::from(integer.size),
            Type::Pointer(_) => 8,
            Type::Array(item, count) => self.size(item).saturating_mul(u64::from(count)),
            Type::Struct(index) => u64::from(self.structs[usize::from(index)].size),
        }
    }

    pub fn align(&self, id: TypeId) -> u64 {
        match self.get(id) {
            Type::Void => 1,
            Type::Integer(integer) => u64::from(integer.size),
            Type::Pointer(_) => 8,
            Type::Array(item, _) => self.align(item),
            Type::Struct(index) => u64::from(self.structs[usize::from(index)].align),
        }
    }

    pub fn integer(&self, id: TypeId) -> Option<Integer> {
        match self.get(id) {
            Type::Integer(integer) => Some(integer),
            _ => None,
        }
    }

    pub fn target(&self, id: TypeId) -> Option<TypeId> {
        match self.get(id) {
            Type::Pointer(target) => Some(target),
            _ => None,
        }
    }

    /// Cabe en un registro.
    pub fn is_scalar(&self, id: TypeId) -> bool {
        matches!(self.get(id), Type::Integer(_) | Type::Pointer(_))
    }

    pub fn field(&self, owner: u16, name: &str) -> Option<Field<'a>> {
        let mut fields = self.fields.iter();
        fields
            .find(|field| field.owner == owner && field.name == *name)
            .copied()
    }
}

/// Cómo guarda un registro de 64 bits un valor de ese tipo. Los de 32 bits van siempre con el signo
/// extendido, también los que no tienen: es lo que dejan las instrucciones de 32 bits.
pub(crate) fn canonical(value: i64, kind: Integer) -> i64 {
    match (kind.size, kind.is_signed) {
        (1, false) => i64::from(value as u8),
        (1, true) => i64::from(value as i8),
        (2, false) => i64::from(value as u16),
        (2, true) => i64::from(value as i16),
        (4, _) => i64::from(value as i32),
        _ => value,
    }
}
