//! Del texto a palabras.

use crate::arena::Text;
use crate::error::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind<'a> {
    /// Aún no se ha leído nada.
    Nothing,
    /// Valor, si es `long` y si es `unsigned`.
    Number(u64, bool, bool),
    Character(u8),
    /// Lo que hay entre las comillas, tal como está escrito.
    Text(&'a str),
    Name(&'a str),
    Word(Word),
    Symbol(Symbol),
    /// `#define`. Su línea acaba en `EndOfLine`.
    Define,
    EndOfLine,
    End,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Token<'a> {
    pub kind: Kind<'a>,
    /// En qué byte empieza.
    pub position: u32,
}

macro_rules! words {
    ($($name:ident $text:literal)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Word { $($name),* }

        impl Word {
            fn find(text: &str) -> Option<Word> {
                match text {
                    $($text => Some(Word::$name),)*
                    _ => None,
                }
            }
        }
    };
}

words! {
    Break "break" Case "case" Char "char" Const "const" Continue "continue" Default "default"
    Do "do" Else "else" Enum "enum" Extern "extern" For "for" If "if" Int "int" Long "long"
    Return "return" Short "short" Signed "signed" Sizeof "sizeof" Static "static"
    Struct "struct" Switch "switch" Typedef "typedef" Unsigned "unsigned" Void "void"
    While "while"
    // Son C, pero este compilador no los entiende: así no se confunden con un nombre.
    Auto "auto" Double "double" Float "float" Goto "goto" Inline "inline" Register "register"
    Restrict "restrict" Union "union" Volatile "volatile"
}

macro_rules! symbols {
    ($($name:ident $text:literal)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Symbol { $($name),* }

        impl Symbol {
            /// De más largo a más corto: gana el primero que encaja.
            const ALL: &[(Symbol, &'static str)] = &[$((Symbol::$name, $text)),*];
        }
    };
}

symbols! {
    Dots "..." ShiftLeftAssign "<<=" ShiftRightAssign ">>="
    Arrow "->" Increment "++" Decrement "--" ShiftLeft "<<" ShiftRight ">>"
    LessEqual "<=" GreaterEqual ">=" Equal "==" NotEqual "!=" And "&&" Or "||"
    AddAssign "+=" SubtractAssign "-=" MultiplyAssign "*=" DivideAssign "/="
    RemainderAssign "%=" AndAssign "&=" OrAssign "|=" XorAssign "^="
    OpenBrace "{" CloseBrace "}" OpenBracket "[" CloseBracket "]" OpenParen "(" CloseParen ")"
    Semicolon ";" Comma "," Dot "." Question "?" Colon ":" Assign "="
    Plus "+" Minus "-" Star "*" Slash "/" Percent "%" Ampersand "&" Bar "|" Caret "^"
    Tilde "~" Bang "!" Less "<" Greater ">"
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Lexer<'a> {
    source: Text<'a>,
    position: usize,
    /// Dentro de una directiva, el final de la línea cuenta.
    in_directive: bool,
}

impl<'a> Lexer<'a> {
    pub const EMPTY: Lexer<'static> = Lexer {
        source: Text::NONE,
        position: 0,
        in_directive: false,
    };

    pub const fn new(source: &'a str) -> Lexer<'a> {
        Lexer {
            source: Text::new(source),
            position: 0,
            in_directive: false,
        }
    }

    fn rest(&self) -> &'a str {
        &self.source.get()[self.position..]
    }

    fn fail<T>(&self, text: &'static str) -> Result<T, Failure<'a>> {
        Err(Failure::new(self.position as u32, text))
    }

    pub fn next(&mut self) -> Result<Token<'a>, Failure<'a>> {
        loop {
            self.skip_blanks()?;
            let position = self.position as u32;
            let token = |kind| Ok(Token { kind, position });
            let rest = self.rest();
            let Some(first) = rest.bytes().next() else {
                // La última línea puede no terminar.
                return token(if core::mem::take(&mut self.in_directive) {
                    Kind::EndOfLine
                } else {
                    Kind::End
                });
            };
            return match first {
                b'\n' => {
                    self.position += 1;
                    self.in_directive = false;
                    token(Kind::EndOfLine)
                }
                b'#' if self.starts_line() => {
                    if self.directive()? {
                        return token(Kind::Define);
                    }
                    continue;
                }
                b'0'..=b'9' => token(self.number()?),
                b'\'' => token(self.character()?),
                b'"' => token(self.text()?),
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    let name = self.take(is_name_byte);
                    token(Word::find(name).map_or(Kind::Name(name), Kind::Word))
                }
                _ => {
                    let found = Symbol::ALL.iter().find(|(_, text)| rest.starts_with(text));
                    let Some((symbol, text)) = found else {
                        return self.fail("this character means nothing here");
                    };
                    self.position += text.len();
                    token(Kind::Symbol(*symbol))
                }
            };
        }
    }

    fn take(&mut self, belongs: impl Fn(u8) -> bool) -> &'a str {
        let rest = self.rest();
        let length = rest.bytes().position(|byte| !belongs(byte));
        let taken = &rest[..length.unwrap_or(rest.len())];
        self.position += taken.len();
        taken
    }

    fn skip_blanks(&mut self) -> Result<(), Failure<'a>> {
        loop {
            let in_directive = self.in_directive;
            self.take(|byte| byte.is_ascii_whitespace() && !(in_directive && byte == b'\n'));
            let rest = self.rest();
            if rest.starts_with("//") {
                self.take(|byte| byte != b'\n');
            } else if let Some(comment) = rest.strip_prefix("/*") {
                let Some(length) = comment.find("*/") else {
                    return self.fail("this comment never ends");
                };
                self.position += length + 4;
            } else {
                return Ok(());
            }
        }
    }

    fn starts_line(&self) -> bool {
        let before = &self.source.get()[..self.position];
        let line = before.rsplit('\n').next().unwrap_or_default();
        !self.in_directive && line.trim().is_empty()
    }

    /// Devuelve si es `#define`. `#include` se salta: lo que declara ya se conoce.
    fn directive(&mut self) -> Result<bool, Failure<'a>> {
        let start = self.position;
        self.position += 1;
        self.take(|byte| byte == b' ' || byte == b'\t');
        match self.take(is_name_byte) {
            "define" => {
                self.in_directive = true;
                Ok(true)
            }
            "include" => {
                if !self.rest().trim_start().starts_with('<') {
                    return self.fail("only the standard headers, like <stdio.h>, can be included");
                }
                self.take(|byte| byte != b'\n');
                Ok(false)
            }
            _ => {
                self.position = start;
                self.fail("only #include and #define are understood")
            }
        }
    }

    fn number(&mut self) -> Result<Kind<'a>, Failure<'a>> {
        let start = self.position;
        let text = self.take(is_name_byte);
        let digits = text.trim_end_matches(['u', 'U', 'l', 'L']);
        let suffix = &text[digits.len()..];
        let (digits, base) = match digits.as_bytes() {
            [b'0', b'x' | b'X', _, ..] => (&digits[2..], 16),
            [b'0', _, ..] => (&digits[1..], 8),
            _ => (digits, 10),
        };
        self.position = start;
        // from_str_radix acepta un signo, pero aquí nunca llega uno.
        let Ok(value) = u64::from_str_radix(digits, base) else {
            return self.fail("this number cannot be written");
        };
        let (mut is_long, mut is_unsigned) = match suffix {
            "" => (false, false),
            "l" | "L" | "ll" | "LL" => (true, false),
            "u" | "U" => (false, true),
            "ul" | "uL" | "Ul" | "UL" | "lu" | "lU" | "Lu" | "LU" | "ull" | "ULL" => (true, true),
            _ => return self.fail("this number cannot be written"),
        };
        if self.source.get()[start + text.len()..].starts_with('.') {
            return self.fail("there are no numbers with decimals");
        }
        self.position += text.len();
        // Crece hasta donde cabe. En hexadecimal u octal, antes que crecer pierde el signo.
        if base != 10 && !is_unsigned {
            is_unsigned = if is_long || value > u64::from(u32::MAX) {
                value > i64::MAX as u64
            } else {
                value > i32::MAX as u64
            };
        }
        let limit = if is_unsigned {
            u64::from(u32::MAX)
        } else {
            i32::MAX as u64
        };
        is_long |= value > limit;
        if !is_unsigned && value > i64::MAX as u64 {
            self.position = start;
            return self.fail("this number is too big");
        }
        Ok(Kind::Number(value, is_long, is_unsigned))
    }

    fn character(&mut self) -> Result<Kind<'a>, Failure<'a>> {
        let mut letters = Letters(&self.source.get().as_bytes()[self.position + 1..]);
        let value = match letters.next() {
            Some(Ok(value)) => value,
            _ => return self.fail("this character cannot be written"),
        };
        if letters.0.first() != Some(&b'\'') {
            return self.fail("there has to be one letter between the quotes");
        }
        self.position = self.source.get().len() - letters.0.len() + 1;
        Ok(Kind::Character(value))
    }

    fn text(&mut self) -> Result<Kind<'a>, Failure<'a>> {
        let inside = &self.source.get()[self.position + 1..];
        let mut is_escaped = false;
        for (length, byte) in inside.bytes().enumerate() {
            match byte {
                b'\n' => break,
                b'"' if !is_escaped => {
                    self.position += length + 2;
                    return Ok(Kind::Text(&inside[..length]));
                }
                _ => is_escaped = byte == b'\\' && !is_escaped,
            }
        }
        self.fail("this text never ends")
    }
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Los bytes que significa lo que hay entre comillas. Un error es un escape que no existe.
pub(crate) struct Letters<'a>(pub &'a [u8]);

fn byte_in_base(digits: &[u8], base: u32) -> Option<u8> {
    let digits = core::str::from_utf8(digits).ok()?;
    u8::from_str_radix(digits, base).ok()
}

impl Iterator for Letters<'_> {
    type Item = Result<u8, ()>;

    fn next(&mut self) -> Option<Result<u8, ()>> {
        let bytes = self.0;
        let first = *bytes.first()?;
        if first != b'\\' {
            self.0 = &self.0[1..];
            return Some(Ok(first));
        }
        let (value, length) = match *bytes.get(1)? {
            b'n' => (b'\n', 2),
            b't' => (b'\t', 2),
            b'r' => (b'\r', 2),
            b'a' => (7, 2),
            b'b' => (8, 2),
            b'f' => (12, 2),
            b'v' => (11, 2),
            b'\\' => (b'\\', 2),
            b'\'' => (b'\'', 2),
            b'"' => (b'"', 2),
            b'?' => (b'?', 2),
            b'x' => {
                let digits = bytes[2..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_hexdigit());
                let end = 2 + digits.count();
                match byte_in_base(&bytes[2..end], 16) {
                    Some(value) => (value, end),
                    None => return Some(Err(())),
                }
            }
            b'0'..=b'7' => {
                let digits = bytes[1..]
                    .iter()
                    .take(3)
                    .take_while(|byte| (b'0'..=b'7').contains(*byte));
                let end = 1 + digits.count();
                match byte_in_base(&bytes[1..end], 8) {
                    Some(value) => (value, end),
                    None => return Some(Err(())),
                }
            }
            _ => return Some(Err(())),
        };
        self.0 = &bytes[length..];
        Some(Ok(value))
    }
}
