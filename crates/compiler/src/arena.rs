//! Una lista con un tope. En la máquina no hay memoria que pedir.

use core::ops::{Deref, DerefMut};

/// Un texto que en reposo son ceros, y no un puntero a ninguna parte: así todo el compilador puede
/// empezar a cero y no ocupa sitio en el ejecutable que lo lleva.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Text<'a>(Option<&'a str>);

impl<'a> Text<'a> {
    pub const NONE: Text<'static> = Text(None);

    pub const fn new(text: &'a str) -> Text<'a> {
        Text(Some(text))
    }

    pub fn get(self) -> &'a str {
        self.0.unwrap_or_default()
    }
}

impl PartialEq<str> for Text<'_> {
    fn eq(&self, other: &str) -> bool {
        self.0 == Some(other)
    }
}

/// Ya no cabe más.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Full;

pub(crate) struct Arena<T, const N: usize> {
    items: [T; N],
    length: usize,
}

impl<T: Copy, const N: usize> Arena<T, N> {
    pub const fn new(empty: T) -> Arena<T, N> {
        Arena {
            items: [empty; N],
            length: 0,
        }
    }

    /// Devuelve en qué posición queda.
    pub fn push(&mut self, item: T) -> Result<usize, Full> {
        let position = self.length;
        *self.items.get_mut(position).ok_or(Full)? = item;
        self.length += 1;
        Ok(position)
    }

    /// Se queda con los primeros.
    pub fn truncate(&mut self, length: usize) {
        self.length = self.length.min(length);
    }

    pub fn clear(&mut self) {
        self.length = 0;
    }
}

impl<T, const N: usize> Deref for Arena<T, N> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.items[..self.length]
    }
}

impl<T, const N: usize> DerefMut for Arena<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.items[..self.length]
    }
}
