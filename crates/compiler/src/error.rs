use core::fmt;

/// Por qué no se puede compilar, y dónde. Solo hay uno: se para en el primero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error<'a> {
    /// Empiezan en 1.
    pub line: u32,
    pub column: u32,
    /// La línea entera, para enseñarla.
    pub source: &'a str,
    pub message: Message<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message<'a> {
    pub text: &'static str,
    /// El nombre del que se habla.
    pub name: Option<&'a str>,
}

impl fmt::Display for Message<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.text)?;
        match self.name {
            Some(name) => write!(formatter, " '{name}'"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Error<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}: {}", self.line, self.column, self.message)
    }
}

/// Un error y en qué byte del texto está.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Failure<'a> {
    pub position: u32,
    pub message: Message<'a>,
}

impl<'a> Failure<'a> {
    pub fn new(position: u32, text: &'static str) -> Failure<'a> {
        Failure {
            position,
            message: Message { text, name: None },
        }
    }

    pub fn about(position: u32, text: &'static str, name: &'a str) -> Failure<'a> {
        Failure {
            position,
            message: Message {
                text,
                name: Some(name),
            },
        }
    }

    pub fn locate(self, source: &'a str) -> Error<'a> {
        let position = source.floor_char_boundary(self.position as usize);
        let before = &source[..position];
        let start = before.rfind('\n').map_or(0, |end| end + 1);
        let line = source[start..].lines().next().unwrap_or_default();
        Error {
            line: line_of(source, position),
            column: before[start..].chars().count() as u32 + 1,
            source: line,
            message: self.message,
        }
    }
}

pub(crate) fn line_of(source: &str, position: usize) -> u32 {
    let before = &source.as_bytes()[..position];
    before.iter().filter(|byte| **byte == b'\n').count() as u32 + 1
}
