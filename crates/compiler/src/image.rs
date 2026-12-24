//! El programa compilado: sus instrucciones, sus datos y el ejecutable con todo.

use crate::arena::{Arena, Full};
use crate::error::Failure;
use crate::machine::{Register, jump};
use crate::parser::{Function, Outcome};

/// Cada zona empieza siempre en el mismo sitio, así que las direcciones se saben sin esperar al
/// final. Todas caben en los 2 MiB que cubre una sola tabla de páginas.
const CODE: u64 = 0x4000_0000;
const CONSTANTS: u64 = 0x4004_0000;
const DATA: u64 = 0x4005_0000;
const LINES: u64 = LineTable::ADDRESS;
const ZEROED: u64 = 0x4008_0000;

/// Lo que puede medir todo lo que empieza a cero.
const MAX_ZEROED: u64 = 16 << 20;

const READ: u32 = 4;
const WRITE: u32 = 2;
const EXECUTE: u32 = 1;
const HEADER_SIZE: usize = 64;
const SEGMENT_SIZE: usize = 56;

/// Lo que ocupa cada parte, en bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub code: usize,
    pub constants: usize,
    pub data: usize,
    pub zeroed: usize,
}

pub(crate) struct Image {
    pub code: Arena<u32, 32768>,
    constants: Arena<u8, 32768>,
    data: Arena<u8, 32768>,
    zeroed: u64,
    /// Dónde se llama y a qué función.
    calls: Arena<(u32, u16), 4096>,
    /// Desde qué instrucción, y en qué byte del texto está escrito. Nada, si es de la biblioteca.
    lines: Arena<(u32, Option<u32>), 4096>,
}

impl Image {
    pub const fn new() -> Image {
        Image {
            code: Arena::new(0),
            constants: Arena::new(0),
            data: Arena::new(0),
            zeroed: 0,
            calls: Arena::new((0, 0)),
            lines: Arena::new((0, None)),
        }
    }

    pub fn clear(&mut self) {
        self.code.clear();
        self.constants.clear();
        self.data.clear();
        self.zeroed = 0;
        self.calls.clear();
        self.lines.clear();
    }

    /// En qué instrucción se está.
    pub fn here(&self) -> u32 {
        self.code.len() as u32
    }

    /// Olvida lo generado desde ahí.
    pub fn back_to(&mut self, start: u32) {
        self.code.truncate(start as usize);
        let calls = self.calls.partition_point(|(at, _)| *at < start);
        self.calls.truncate(calls);
        let lines = self.lines.partition_point(|(at, _)| *at < start);
        self.lines.truncate(lines);
    }

    pub fn call(&mut self, function: u16) -> Result<(), Full> {
        self.calls.push((self.here(), function))?;
        self.code.push(0).map(drop)
    }

    /// Lo que viene ahora sale de ahí.
    pub fn mark(&mut self, position: Option<u32>) -> Result<(), Full> {
        let here = self.here();
        match self.lines.last_mut() {
            Some((_, last)) if *last == position => Ok(()),
            Some((at, last)) if *at == here => {
                *last = position;
                Ok(())
            }
            _ => self.lines.push((here, position)).map(drop),
        }
    }

    pub fn connect_calls<'a>(&mut self, functions: &[Function<'a>]) -> Outcome<'a, ()> {
        for (at, function) in self.calls.iter() {
            let mut function = functions[usize::from(*function)];
            while let Some(other) = function.same_as {
                function = functions[usize::from(other)];
            }
            let Some(start) = function.start else {
                let text = "this function is never written:";
                return Err(Failure::about(0, text, function.name.get()));
            };
            let distance = (start as i32 - *at as i32) * 4;
            self.code[*at as usize] = jump(Register::RETURN, distance);
        }
        Ok(())
    }

    /// Dónde irá la próxima constante.
    pub fn constants(&self) -> i64 {
        (CONSTANTS as usize + self.constants.len()) as i64
    }

    pub fn add_constant(&mut self, byte: u8) -> Result<(), Full> {
        self.constants.push(byte).map(drop)
    }

    /// Sitio que empieza a cero. No ocupa en el fichero.
    pub fn reserve(&mut self, size: u64, align: u64) -> Result<i64, Full> {
        let start = self.zeroed.next_multiple_of(align);
        let end = start + size;
        if end > MAX_ZEROED {
            return Err(Full);
        }
        self.zeroed = end;
        Ok((ZEROED + start) as i64)
    }

    pub fn align_data(&mut self, align: u64) -> Result<u32, Full> {
        let start = self.data.len().next_multiple_of(align as usize);
        self.fill_data(start)?;
        Ok(start as u32)
    }

    pub fn fill_data(&mut self, length: usize) -> Result<(), Full> {
        while self.data.len() < length {
            self.data.push(0)?;
        }
        Ok(())
    }

    pub fn write_data(&mut self, offset: usize, bytes: &[u8]) -> Result<(), Full> {
        self.fill_data(offset + bytes.len())?;
        self.data[offset..offset + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    pub fn data_address(&self, offset: u32) -> i64 {
        (DATA + u64::from(offset)) as i64
    }

    pub fn summary(&self) -> Summary {
        Summary {
            code: self.code.len() * 4,
            constants: self.constants.len(),
            data: self.data.len(),
            zeroed: self.zeroed as usize,
        }
    }

    pub fn write<E>(
        &self,
        start: u32,
        source: &str,
        mut sink: impl FnMut(&[u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        let summary = self.summary();
        let lines = LineTable::HEADER + self.lines.len() * LineTable::ENTRY + source.len();
        // Dónde va, con qué permisos, cuánto hay en el fichero y cuánto mide.
        let segments = [
            (CODE, READ | EXECUTE, summary.code, summary.code),
            (CONSTANTS, READ, summary.constants, summary.constants),
            (DATA, READ | WRITE, summary.data, summary.data),
            (LINES, READ, lines, lines),
            (ZEROED, READ | WRITE, 0, summary.zeroed),
        ];
        let used = segments.iter().filter(|segment| segment.3 > 0);
        let count = used.clone().count();

        let mut header = [0; HEADER_SIZE];
        put(&mut header, 0, b"\x7fELF\x02\x01\x01");
        // Ejecutable, RISC-V, versión 1.
        put(&mut header, 16, &2u16.to_le_bytes());
        put(&mut header, 18, &243u16.to_le_bytes());
        put(&mut header, 20, &1u32.to_le_bytes());
        put(
            &mut header,
            24,
            &(CODE + u64::from(start) * 4).to_le_bytes(),
        );
        put(&mut header, 32, &(HEADER_SIZE as u64).to_le_bytes());
        put(&mut header, 52, &(HEADER_SIZE as u16).to_le_bytes());
        put(&mut header, 54, &(SEGMENT_SIZE as u16).to_le_bytes());
        put(&mut header, 56, &(count as u16).to_le_bytes());
        sink(&header)?;

        let mut offset = HEADER_SIZE + count * SEGMENT_SIZE;
        for (address, permissions, in_file, size) in used {
            let mut segment = [0; SEGMENT_SIZE];
            put(&mut segment, 0, &1u32.to_le_bytes());
            put(&mut segment, 4, &permissions.to_le_bytes());
            put(&mut segment, 8, &(offset as u64).to_le_bytes());
            put(&mut segment, 16, &address.to_le_bytes());
            put(&mut segment, 24, &address.to_le_bytes());
            put(&mut segment, 32, &(*in_file as u64).to_le_bytes());
            put(&mut segment, 40, &(*size as u64).to_le_bytes());
            put(&mut segment, 48, &1u64.to_le_bytes());
            sink(&segment)?;
            offset += in_file;
        }

        let mut buffer = Buffer::new(&mut sink);
        for word in self.code.iter() {
            buffer.add(&word.to_le_bytes())?;
        }
        buffer.add(&self.constants)?;
        buffer.add(&self.data)?;
        self.write_lines(source, &mut buffer)?;
        buffer.flush()
    }

    fn write_lines<E, S: FnMut(&[u8]) -> Result<(), E>>(
        &self,
        source: &str,
        buffer: &mut Buffer<'_, S>,
    ) -> Result<(), E> {
        buffer.add(&LineTable::MAGIC)?;
        buffer.add(&(self.lines.len() as u32).to_le_bytes())?;
        buffer.add(&(source.len() as u32).to_le_bytes())?;
        // Van casi en orden: contar desde el anterior evita empezar siempre por el principio.
        let bytes = source.as_bytes();
        let (mut known, mut line) = (0, 1);
        let count = |from: usize, to: usize| {
            let between = bytes[from..to].iter();
            between.filter(|byte| **byte == b'\n').count() as u32
        };
        for (at, position) in self.lines.iter() {
            let number = match position {
                Some(position) => {
                    let position = (*position as usize).min(bytes.len());
                    line = if position >= known {
                        line + count(known, position)
                    } else {
                        line - count(position, known)
                    };
                    known = position;
                    line
                }
                None => 0,
            };
            buffer.add(&(at * 4).to_le_bytes())?;
            buffer.add(&number.to_le_bytes())?;
        }
        buffer.add(bytes)
    }
}

/// De qué línea sale cada instrucción, y el texto del programa. Va dentro del ejecutable, siempre
/// en la misma dirección, para que quien mire la memoria sepa qué se está ejecutando.
#[derive(Clone, Copy, Debug)]
pub struct LineTable<'a> {
    entries: &'a [u8],
    source: &'a [u8],
}

impl<'a> LineTable<'a> {
    pub const ADDRESS: u64 = 0x4006_0000;
    const MAGIC: [u8; 8] = *b"C lines\0";
    pub const HEADER: usize = 16;
    const ENTRY: usize = 8;

    /// Cuánto mide entera, según su principio. `None` si ahí no hay una.
    pub fn length(header: &[u8; LineTable::HEADER]) -> Option<usize> {
        let (magic, rest) = header.split_at(8);
        let [count, source] = [number(rest, 0)?, number(rest, 4)?].map(|number| number as usize);
        let entries = count.checked_mul(LineTable::ENTRY)?;
        (magic == LineTable::MAGIC)
            .then_some(LineTable::HEADER)?
            .checked_add(entries)?
            .checked_add(source)
    }

    pub fn parse(bytes: &'a [u8]) -> Option<LineTable<'a>> {
        let length = LineTable::length(bytes.first_chunk()?)?;
        let count = number(bytes, 8)? as usize;
        let rest = bytes.get(LineTable::HEADER..length)?;
        let (entries, source) = rest.split_at_checked(count * LineTable::ENTRY)?;
        Some(LineTable { entries, source })
    }

    pub fn source(&self) -> &'a str {
        core::str::from_utf8(self.source).unwrap_or_default()
    }

    /// La línea de la que sale la instrucción de esa dirección; la primera es la 1. Nada si es de la
    /// biblioteca o no es de este programa.
    pub fn line(&self, address: u64) -> Option<u32> {
        let at = u32::try_from(address.checked_sub(CODE)?).ok()?;
        let (entries, _) = self.entries.as_chunks::<{ LineTable::ENTRY }>();
        let after =
            entries.partition_point(|entry| number(entry, 0).is_some_and(|from| from <= at));
        let entry = entries.get(after.checked_sub(1)?)?;
        number(entry, 4).filter(|line| *line > 0)
    }
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}

fn put(place: &mut [u8], at: usize, bytes: &[u8]) {
    place[at..at + bytes.len()].copy_from_slice(bytes);
}

/// Junta lo que se escribe para no llamar por cada instrucción.
struct Buffer<'s, S> {
    sink: &'s mut S,
    bytes: [u8; 512],
    length: usize,
}

impl<'s, E, S: FnMut(&[u8]) -> Result<(), E>> Buffer<'s, S> {
    fn new(sink: &'s mut S) -> Buffer<'s, S> {
        Buffer {
            sink,
            bytes: [0; 512],
            length: 0,
        }
    }

    fn add(&mut self, mut bytes: &[u8]) -> Result<(), E> {
        while !bytes.is_empty() {
            let room = self.bytes.len() - self.length;
            let (now, later) = bytes.split_at(bytes.len().min(room));
            self.bytes[self.length..self.length + now.len()].copy_from_slice(now);
            self.length += now.len();
            bytes = later;
            if self.length == self.bytes.len() {
                self.flush()?;
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), E> {
        let length = core::mem::take(&mut self.length);
        if length == 0 {
            return Ok(());
        }
        (self.sink)(&self.bytes[..length])
    }
}
