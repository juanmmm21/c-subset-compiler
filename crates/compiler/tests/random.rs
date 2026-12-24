//! Programas inventados, siempre los mismos, comparados con gcc. Solo hacen lo que C deja
//! definido, menos dar la vuelta al pasarse, que se le pide a gcc.
#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Write;

use common::{run, run_with_gcc};

const TYPES: [&str; 8] = [
    "int",
    "unsigned",
    "long",
    "unsigned long",
    "char",
    "signed char",
    "short",
    "unsigned short",
];
const BINARY: [&str; 16] = [
    "+", "-", "*", "&", "|", "^", "==", "!=", "<", "<=", ">", ">=", "&&", "||", "+", "-",
];
const NUMBERS: [&str; 16] = [
    "0",
    "1",
    "2",
    "-1",
    "7",
    "255",
    "256",
    "-2048",
    "2047",
    "4096",
    "65535",
    "2147483647",
    "0x80000000",
    "0xffffffffffff",
    "-129",
    "1000003",
];

struct Writer {
    seed: u64,
    text: String,
    names: Vec<String>,
    /// Los tipos de los parámetros de cada función que ya hay.
    functions: usize,
    loops: usize,
}

impl Writer {
    fn below(&mut self, limit: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 20) as usize % limit
    }

    fn pick<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }

    fn name(&mut self) -> String {
        let index = self.below(self.names.len());
        self.names[index].clone()
    }

    fn value(&mut self, depth: usize) -> String {
        if depth == 0 {
            return match self.below(3) {
                0 => self.pick(&NUMBERS).into(),
                _ => self.name(),
            };
        }
        let deeper = depth - 1;
        match self.below(16) {
            0 => format!("({})({})", self.pick(&TYPES), self.value(deeper)),
            1 => format!("{}({})", self.pick(&["-", "~", "!"]), self.value(deeper)),
            2 => format!(
                "({} ? {} : {})",
                self.value(deeper),
                self.value(deeper),
                self.value(deeper)
            ),
            // Entre algo que nunca es cero ni menos uno.
            3 => format!(
                "({} {} (({} & 15) + 1))",
                self.value(deeper),
                self.pick(&["/", "%"]),
                self.value(deeper)
            ),
            4 => format!(
                "({} {} {})",
                self.value(deeper),
                self.pick(&["/", "%"]),
                self.pick(&["1", "2", "8", "3", "10", "1024", "7u", "16ul"])
            ),
            5 | 6 => format!(
                "({} {} ({} & 31))",
                self.value(deeper),
                self.pick(&["<<", ">>"]),
                self.value(deeper)
            ),
            7 => format!("list[{} & 7]", self.value(deeper)),
            8 if self.functions > 0 => {
                let function = self.below(self.functions);
                let count = function % 5 + 1;
                let values: Vec<String> = (0..count).map(|_| self.value(deeper)).collect();
                format!("f{function}({})", values.join(", "))
            }
            // Pocas, para que las demás puedan vivir en un registro.
            9 => format!("*(&{} + 0)", self.pick(&["p0", "list[3]"])),
            _ => format!(
                "({} {} {})",
                self.value(deeper),
                self.pick(&BINARY),
                self.value(deeper)
            ),
        }
    }

    fn statement(&mut self, depth: usize, indent: usize) {
        let margin = "    ".repeat(indent);
        let name = self.name();
        match self.below(if depth == 0 { 5 } else { 9 }) {
            0 | 1 => {
                let value = self.value(3);
                writeln!(self.text, "{margin}{name} = {value};").unwrap();
            }
            2 => {
                let operator = self.pick(&["+=", "-=", "*=", "&=", "|=", "^="]);
                let value = self.value(2);
                writeln!(self.text, "{margin}{name} {operator} {value};").unwrap();
            }
            3 => {
                let change = self.pick(&["++", "--"]);
                let (value, other) = (self.value(1), self.name());
                writeln!(self.text, "{margin}list[{value} & 7]{change};").unwrap();
                writeln!(
                    self.text,
                    "{margin}if ({other}{change} > 3) {change}{name};"
                )
                .unwrap();
            }
            4 => {
                let (index, value) = (self.value(1), self.value(2));
                let operator =
                    self.pick(&["=", "+=", "^=", "<<= 3 &", "/= 1 + (7 &", "%= 2 + (7 &"]);
                let close = if operator.contains('(') { ")" } else { "" };
                writeln!(
                    self.text,
                    "{margin}list[{index} & 7] {operator} {value}{close};"
                )
                .unwrap();
            }
            5 | 6 => {
                let value = self.value(2);
                writeln!(self.text, "{margin}if ({value}) {{").unwrap();
                self.block(depth, indent);
                writeln!(self.text, "{margin}}} else {{").unwrap();
                self.block(depth, indent);
                writeln!(self.text, "{margin}}}").unwrap();
            }
            7 => {
                let (index, limit) = (self.loops, self.below(5) + 1);
                self.loops += 1;
                let value = self.value(1);
                writeln!(
                    self.text,
                    "{margin}for (int i{index} = 0; i{index} < {limit}; i{index}++) {{"
                )
                .unwrap();
                let jump = self.pick(&["break", "continue"]);
                writeln!(self.text, "{margin}    if ({value} == i{index}) {jump};").unwrap();
                self.block(depth, indent);
                writeln!(self.text, "{margin}}}").unwrap();
            }
            _ => {
                let value = self.value(2);
                writeln!(self.text, "{margin}switch ({value} & 3) {{").unwrap();
                for case in ["case 0", "case 2", "default"] {
                    writeln!(self.text, "{margin}{case}:").unwrap();
                    self.block(depth, indent);
                    if self.below(3) > 0 {
                        writeln!(self.text, "{margin}    break;").unwrap();
                    }
                }
                writeln!(self.text, "{margin}}}").unwrap();
            }
        }
    }

    fn block(&mut self, depth: usize, indent: usize) {
        for _ in 0..self.below(2) + 1 {
            self.statement(depth - 1, indent + 1);
        }
    }

    fn function(&mut self, index: usize) {
        self.names.clear();
        let parameters: Vec<String> = (0..index % 5 + 1)
            .map(|parameter| {
                self.names.push(format!("p{parameter}"));
                format!("{} p{parameter}", self.pick(&TYPES))
            })
            .collect();
        let returns = self.pick(&TYPES);
        writeln!(
            self.text,
            "{returns} f{index}({}) {{",
            parameters.join(", ")
        )
        .unwrap();
        self.body(6, 4);
        let value = self.value(3);
        writeln!(self.text, "    return {value};\n}}").unwrap();
        self.functions = index + 1;
    }

    fn body(&mut self, variables: usize, statements: usize) {
        let kind = self.pick(&TYPES);
        writeln!(
            self.text,
            "    {kind} list[8] = {{3, 1, 4, 1, 5, 9, 2, 6}};"
        )
        .unwrap();
        for variable in 0..variables {
            let (kind, value) = (self.pick(&TYPES), self.value(1));
            // La primera, en `main`, no tiene otras con las que empezar.
            writeln!(self.text, "    {kind} v{variable} = {value};").unwrap();
            self.names.push(format!("v{variable}"));
        }
        for _ in 0..statements {
            self.statement(2, 1);
        }
    }

    fn program(seed: u64) -> String {
        let mut writer = Writer {
            seed: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            text: "#include <stdio.h>\n".into(),
            names: Vec::new(),
            functions: 0,
            loops: 0,
        };
        for index in 0..5 {
            writer.function(index);
        }
        writer.text.push_str("int main(void) {\n    int p0 = 1;\n");
        writer.names = vec!["p0".into()];
        writer.body(12, 14);
        writer.text.push_str("    long all = 0;\n");
        writer
            .text
            .push_str("    for (int i = 0; i < 8; i++) all = all * 31 + list[i];\n");
        for name in writer.names.clone() {
            writeln!(writer.text, "    printf(\"{name} %ld\\n\", (long){name});").unwrap();
        }
        writer
            .text
            .push_str("    printf(\"%ld\\n\", all);\n    return (int)all & 127;\n}\n");
        writer.text
    }
}

fn compare(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let source = Writer::program(seed);
        if let Ok(folder) = std::env::var("KEEP") {
            std::fs::write(format!("{folder}/{seed}.c"), &source).unwrap();
        }
        let theirs = run_with_gcc(&source, &format!("random-{seed}"));
        let ours = std::panic::catch_unwind(|| run(&source));
        let ours = ours.unwrap_or_else(|_| panic!("falla con la semilla {seed}"));
        assert_eq!(ours, theirs, "con la semilla {seed}");
    }
}

/// Más con `SEEDS=5000`.
#[test]
fn random_programs_do_the_same_as_with_gcc() {
    let count = std::env::var("SEEDS").map_or(160, |count| count.parse().unwrap());
    let threads = 8;
    std::thread::scope(|scope| {
        for thread in 0..threads {
            scope.spawn(move || {
                compare(thread * count / threads..(thread + 1) * count / threads);
            });
        }
    });
}
