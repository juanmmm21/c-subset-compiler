//! Lo que gcc no puede decir: cómo se entiende el programa con el sistema.
#![allow(clippy::unwrap_used)]

mod common;

use c_compiler::LineTable;
use common::{Computer, Pause, compile, run, run_with};
use rv64_core::trap::Exception;

#[test]
fn arguments_come_in_words() {
    let source = "int main(int count, char **arguments) {
        for (int i = 1; i < count; i++) printf(\"%d %s\\n\", i, arguments[i]);
        return count;
    }";
    let result = run_with(source, "one  two three");
    assert_eq!(
        (result.output.as_str(), result.code),
        ("1 one\n2 two\n3 three\n", 4)
    );
    assert_eq!(run_with(source, "").code, 1);
    assert_eq!(run_with(source, "   ").code, 1);
    let longest = "a ".repeat(64);
    assert_eq!(run_with(source, &longest).code, 65);
    assert_eq!(run_with(source, &"b".repeat(128)).output.len(), 128 + 3);
}

#[test]
fn it_reads_lines_and_keys() {
    let source = "int main(void) {
        int letter;
        while ((letter = getchar()) != EOF) putchar(toupper(letter));
        printf(\"%d\\n\", getkey(100));
        return 0;
    }";
    let mut computer = Computer::load(&compile(source).unwrap(), "");
    // Con borrar, con flechas y con el fin de la entrada.
    computer.input = b"ab\x7fc\x1b[A\x1b[3~d\r\xc3\xb1\x7fn\r\x04k".to_vec();
    let result = computer.finish();
    assert_eq!(result.output, "ab\x08\x1b[Kcd\nACD\nñ\x08\x1b[Kn\nN\n107\n");
}

#[test]
fn what_is_asked_is_seen_before_waiting() {
    let source = "int main(void) { printf(\"key?\"); getkey(1); printf(\"line?\"); getchar(); }";
    let mut computer = Computer::load(&compile(source).unwrap(), "");
    computer.input = b"ab\r".to_vec();
    computer.finish();
    assert_eq!(computer.waits, [4, 9, 10]);
}

#[test]
fn a_line_too_long_is_cut() {
    let source = "int main(void) {
        int count = 0;
        while (getchar() != '\\n') count++;
        int after = getchar();
        printf(\"%d %c\", count, after);
    }";
    let mut computer = Computer::load(&compile(source).unwrap(), "");
    computer.input = [&[b'x'; 400][..], b"\rend\r"].concat();
    let output = computer.finish().output;
    assert!(output.ends_with("254 e"), "{output}");
}

#[test]
fn without_a_terminal_it_stops() {
    let source = "int main(void) { puts(\"nobody\"); return 0; }";
    let mut computer = Computer::load(&compile(source).unwrap(), "");
    computer.is_deaf = true;
    assert_eq!(computer.finish().code, 102);
}

#[test]
fn the_output_goes_line_by_line() {
    let source = "int main(void) {
        for (int i = 0; i < 10; i++) printf(\"%d \", i);
        putchar('\\n');
        printf(\"no end\");
        sleep(2);
        usleep(1500);
        printf(\"%ld\", clock());
    }";
    let mut computer = Computer::load(&compile(source).unwrap(), "");
    let result = computer.finish();
    assert_eq!(result.output, "0 1 2 3 4 5 6 7 8 9 \nno end2002");
    assert_eq!((result.code, computer.writes, computer.slept), (0, 3, 2002));
}

/// Y la biblioteca sigue usando los suyos.
#[test]
fn a_program_can_have_its_own_names() {
    let source = "int isdigit = 3;
    int strlen(int a) { return a * 2; }
    void *malloc(size_t size) { return NULL; }
    int main(void) {
        int puts = 4;
        printf(\"%5d|%s\\n\", isdigit, \"text\");
        return strlen(puts) + (calloc(1, 1) == NULL);
    }";
    let result = run(source);
    assert_eq!((result.output.as_str(), result.code), ("    3|text\n", 8));
}

#[test]
fn what_starts_at_zero_does() {
    let source = "char zeroed[3000000]; int start = 5;
    int main(void) {
        int total = start;
        for (int i = 0; i < 3000000; i += 1000) total += zeroed[i];
        zeroed[2999999] = 1;
        return total + zeroed[2999999];
    }";
    assert_eq!(run(source).code, 6);
}

fn fault(source: &str) -> Exception {
    let mut computer = Computer::load(&compile(source).unwrap(), "");
    match computer.run(100_000_000) {
        Some(Pause::Fault(exception, _)) => exception,
        Some(Pause::Exit(code)) => panic!("acaba con {code}"),
        None => panic!("no acaba"),
    }
}

#[test]
fn a_program_that_goes_wrong_is_stopped() {
    let null = fault("int main(void) { int *p = NULL; return *p; }");
    assert_eq!(null, Exception::LoadPageFault(0));
    let text = fault("int main(void) { char *p = \"constant\"; p[0] = 'x'; }");
    assert_eq!(text, Exception::StorePageFault(0x4004_0000));
    let endless = fault("int f(int n) { return f(n + 1) + 1; }\nint main(void) { return f(0); }");
    assert!(
        matches!(endless, Exception::StorePageFault(_)),
        "{endless:?}"
    );
}

/// Más de lo que alcanza un salto corto, y más de lo que alcanza una suma con la pila.
#[test]
fn long_functions_and_big_frames_work() {
    let lines = "if (a % 2) a = a * 3 + b; else a = a / 2 - b;\n".repeat(120);
    let source = format!(
        "int main(void) {{ int a = 7, b = 1; char big[5000]; big[4999] = 3;
        for (int i = 0; i < 3; i++) {{ {lines} }}
        printf(\"%d %d\\n\", a, big[4999]); return 0; }}"
    );
    let expected = common::run_with_gcc(&format!("#include <stdio.h>\n{source}"), "long");
    assert_eq!(run(&source), expected);
}

#[test]
fn every_instruction_knows_its_line() {
    let source = "int twice(int n) {\n    return n * 2;\n}\n\nint main(void) {\n    int a = 1;\n    while (a < 50)\n        a = twice(a);\n    return a;\n}\n";
    let mut computer = Computer::load(&compile(source).unwrap(), "");
    let header = computer.memory(LineTable::ADDRESS, LineTable::HEADER);
    let length = LineTable::length(header.first_chunk().unwrap()).unwrap();
    let bytes = computer.memory(LineTable::ADDRESS, length).to_vec();
    let table = LineTable::parse(&bytes).unwrap();
    assert_eq!(table.source(), source);
    let mut lines = Vec::new();
    while computer.run(1).is_none() {
        let line = table.line(computer.machine.hart.pc);
        if let Some(line) = line
            && lines.last() != Some(&line)
        {
            lines.push(line);
        }
    }
    // La llave que cierra es donde se devuelve el sitio de la pila.
    let round = [7, 8, 1, 2, 3, 8];
    let expected: Vec<u32> = [&[5, 6][..], &round.repeat(6), &[7, 9, 10]].concat();
    assert_eq!(lines, expected);
    assert_eq!(table.line(0), None);
    assert_eq!(LineTable::length(&[0; LineTable::HEADER]), None);
}

#[test]
fn a_table_that_is_cut_is_not_one() {
    let file = compile("int main(void) { return 0; }").unwrap();
    let computer = Computer::load(&file, "");
    let bytes = computer.memory(LineTable::ADDRESS, 4096).to_vec();
    let length = LineTable::length(bytes.first_chunk().unwrap()).unwrap();
    assert!(LineTable::parse(&bytes[..length]).is_some());
    for cut in 0..length {
        assert!(LineTable::parse(&bytes[..cut]).is_none());
    }
}

/// El mismo compilador sirve para varios programas, y no se acuerda del anterior.
#[test]
fn the_same_source_gives_the_same_file() {
    let (one, other) = (
        include_str!("programs/algorithms.c"),
        include_str!("programs/structs.c"),
    );
    let mut compiler = Box::new(c_compiler::Compiler::new());
    let mut file = |source: &'static str| {
        let mut file = Vec::new();
        let compiled = compiler.compile(source);
        let written: Result<(), ()> = compiler.write(source, |bytes| {
            file.extend_from_slice(bytes);
            Ok(())
        });
        (compiled.is_ok(), written, file)
    };
    let first = file(one);
    assert!(first.0);
    assert!(!file("int main(void) { return none; }").0);
    assert!(file(other).0);
    assert_eq!(file(one), first);
}

#[test]
fn a_sink_that_fails_stops_the_file() {
    let source = "int main(void) { return 0; }";
    let mut compiler = Box::new(c_compiler::Compiler::new());
    compiler.compile(source).unwrap();
    let mut calls = 0;
    let written = compiler.write(source, |_| {
        calls += 1;
        Err("full")
    });
    assert_eq!((written, calls), (Err("full"), 1));
}
