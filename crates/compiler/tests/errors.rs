//! Un programa mal escrito tiene que decir qué le pasa y dónde.
#![allow(clippy::unwrap_used)]

mod common;

use common::compile;

#[test]
fn every_mistake_is_told_with_its_place() {
    let cases = [
        (
            "int main(void) {\n    return x;\n}",
            "2:12: there is nothing called 'x'",
        ),
        (
            "int main(void) {\n    int a = 1\n    return a;\n}",
            "3:5: a ; is missing before this",
        ),
        (
            "int main(void) { return 0; ",
            "1:28: a } is missing at the end",
        ),
        (
            "int main(void) { foo(1); }",
            "1:18: there is nothing called 'foo'",
        ),
        (
            "int f(int a);\nint main(void) { return f(1); }",
            "2:25: this function is never written: 'f'",
        ),
        (
            "int f(int a) { return a; }\nint main(void) { return f(1, 2); }",
            "2:30: this function does not take so much",
        ),
        (
            "int f(int a, int b) { return a; }\nint main(void) { return f(1); }",
            "2:25: this function needs more than that",
        ),
        (
            "int f(void) { return 1; }",
            "1:1: there is no main function",
        ),
        (
            "float x;\nint main(void) { return 0; }",
            "1:1: there are no numbers with decimals",
        ),
        (
            "int main(void) { double y = 1.5; }",
            "1:18: there are no numbers with decimals",
        ),
        (
            "int main(void) { int y = 1.5; }",
            "1:26: there are no numbers with decimals",
        ),
        (
            "union u { int a; };\nint main(void) { return 0; }",
            "1:1: there are no unions",
        ),
        ("int main(void) { goto end; }", "1:18: there is no goto"),
        (
            "int main(void) { int a; int a; }",
            "1:29: there is already something called 'a'",
        ),
        (
            "int a;\nchar a;\nint main(void) { }",
            "2:6: there is already something called 'a'",
        ),
        (
            "int f(int a) { return 1; }\nint f(int a) { return 1; }\nint main(void) { }",
            "2:5: there is already something called 'f'",
        ),
        (
            "int f(int a);\nlong f(int a) { return 1; }\nint main(void) { }",
            "2:6: this was declared in another way before: 'f'",
        ),
        (
            "int main(void) { 5 = 3; }",
            "1:20: this cannot be given a value",
        ),
        (
            "int main(void) { int a[3]; a = 0; }",
            "1:30: an array cannot be given a value whole: go one by one",
        ),
        (
            "int main(void) { int *p; p * 2; }",
            "1:28: this cannot be done with a pointer",
        ),
        (
            "int main(void) { int a; *a = 1; }",
            "1:25: this is not a pointer",
        ),
        (
            "int main(void) { int a; a.x = 1; }",
            "1:26: this is not a struct",
        ),
        (
            "struct p { int x; };\nint main(void) { struct p a; a.y = 1; }",
            "2:32: this struct has no field called 'y'",
        ),
        (
            "struct p { int x; };\nint main(void) { struct p *a; a.x = 1; }",
            "2:32: this is not a struct",
        ),
        (
            "struct p { int x; };\nint main(void) { struct p a; a->x = 1; }",
            "2:31: this does not point to a struct",
        ),
        (
            "struct p { int x; };\nint f(struct p a) { return 1; }\nint main(void) { }",
            "2:7: only numbers and pointers can be passed",
        ),
        (
            "struct p { int x; };\nstruct p f(void) { }\nint main(void) { }",
            "2:10: a function can only return a number, a pointer or nothing",
        ),
        (
            "struct p { int x; }; struct q { int x; };\nint main(void) { struct p a; struct q b; a = b; }",
            "2:44: this is not a struct of the same kind",
        ),
        (
            "int main(void) { struct none a; }",
            "1:30: this struct is not written yet",
        ),
        (
            "int main(void) { break; }",
            "1:18: there is nothing to break out of here",
        ),
        (
            "int main(void) { continue; }",
            "1:18: there is no loop to continue here",
        ),
        (
            "int main(void) { case 1: ; }",
            "1:18: there is no switch around this",
        ),
        (
            "int main(void) { switch (1) { case 1: case 1: ; } }",
            "1:39: this case is already there",
        ),
        (
            "int main(void) { switch (1) { default: default: ; } }",
            "1:40: this case is already there",
        ),
        (
            "int main(void) { int n = 3; switch (1) { case n: ; } }",
            "1:47: this has to be a number known beforehand",
        ),
        (
            "int main(void) { int n = 3; int a[n]; }",
            "1:35: this has to be a number known beforehand",
        ),
        (
            "int main(void) { int a[0]; }",
            "1:23: an array cannot have this size",
        ),
        (
            "int main(void) { int a[-1]; }",
            "1:23: an array cannot have this size",
        ),
        (
            "int n = 4; int m = n;\nint main(void) { }",
            "1:20: this value has to be known beforehand",
        ),
        (
            "int main(void) { char *s = \"open; }",
            "1:28: this text never ends",
        ),
        (
            "int main(void) { char s = 'ab'; }",
            "1:27: there has to be one letter between the quotes",
        ),
        (
            "int main(void) { char s = ''; }",
            "1:27: there has to be one letter between the quotes",
        ),
        (
            "int main(void) { /* open }",
            "1:18: this comment never ends",
        ),
        (
            "int main(void) { int a = 1 $ 2; }",
            "1:28: this character means nothing here",
        ),
        (
            "int main(void) { int 2a; }",
            "1:22: this number cannot be written",
        ),
        (
            "int main(void) { int a = 09; }",
            "1:26: this number cannot be written",
        ),
        (
            "int main(void) { int a = 99999999999999999999; }",
            "1:26: this number cannot be written",
        ),
        (
            "int main(void) { int *p = 5; }",
            "1:27: a pointer goes here, and this is a number",
        ),
        (
            "int main(void) { int *p; char *q = p; }",
            "1:36: this points to something of another type",
        ),
        (
            "int main(void) { int a = \"text\"; }",
            "1:26: a number goes here, and this is a pointer",
        ),
        (
            "int main(void) { char *p = 0; int a = p; }",
            "1:39: a number goes here, and this is a pointer",
        ),
        (
            "void f(void) { return 1; }\nint main(void) { }",
            "1:23: this function gives nothing back",
        ),
        (
            "int f(void) { return; }\nint main(void) { }",
            "1:21: this function has to give something back",
        ),
        (
            "void f(void) { }\nint main(void) { int a = f(); }",
            "2:26: this gives no value",
        ),
        (
            "int main(void) { if (1 { } }",
            "1:24: a ) is missing before this",
        ),
        ("int main(void) { while () { } }", "1:25: a value goes here"),
        (
            "int main(void) { for (int i = 0, i < 3; i++) { } }",
            "1:34: there is already something called 'i'",
        ),
        (
            "int main(void) { do { } }",
            "1:25: the while of this do is missing",
        ),
        (
            "int main(void) { else { } }",
            "1:18: there is no if for this else",
        ),
        (
            "int main(void) { int a[2] = {1, 2, 3}; }",
            "1:36: there are more values than places",
        ),
        (
            "int main(void) { char s[2] = \"long\"; }",
            "1:30: this text does not fit",
        ),
        (
            "int main(void) { int a[2] = 1; }",
            "1:29: the values of an array go between { and }",
        ),
        (
            "#define F(x) x\nint main(void) { }",
            "1:10: #define can only give a name to a number",
        ),
        (
            "#if 1\nint main(void) { }",
            "1:1: only #include and #define are understood",
        ),
        (
            "#define N\nint main(void) { return N; }",
            "1:10: #define needs a number here",
        ),
        (
            "int main(void) { int (*f)(int); }",
            "1:22: pointers to functions and to arrays cannot be declared",
        ),
        (
            "int main(void) { return main; }",
            "1:25: a function can only be called, with ( )",
        ),
        (
            "int (*p)[3];\nint main(void) { }",
            "1:5: pointers to functions and to arrays cannot be declared",
        ),
        (
            "extern int a;\nint main(void) { return a; }",
            "1:12: there is only one file, so there is nothing extern",
        ),
        (
            "int main(void) { int a = sizeof(void); }",
            "1:26: this has no size",
        ),
        (
            "int main(void) { void v; }",
            "1:23: nothing can be of type void",
        ),
        (
            "enum { A, A };\nint main(void) { }",
            "1:11: there is already something called 'A'",
        ),
        (
            "typedef int number;\nint main(void) { return number; }",
            "2:25: this is a type, not a value: 'number'",
        ),
        ("int main(void) { 1 / 0; }", "1:20: this divides by zero"),
        (
            "int main(void) { return &5; }",
            "1:25: this is not kept anywhere, so it has no address",
        ),
        (
            "int main(void) { return &main; }",
            "1:26: a function can only be called, with ( )",
        ),
        (
            "int main(void) { printf(1, 2, 3); }",
            "1:25: a pointer goes here, and this is a number",
        ),
        ("", "1:1: there is no main function"),
        ("hello", "1:1: there is no type called 'hello'"),
        ("}", "1:1: a declaration goes here"),
        ("int main(void) { } }", "1:20: a declaration goes here"),
        ("int main(void) { return 0; } int", "1:33: a name goes here"),
        (
            "int main(void) { á = 1; }",
            "1:18: this character means nothing here",
        ),
        (
            "int main(void) { int register_ = 1; volatile int b = 2; inline; }",
            "1:37: this compiler does not know this word",
        ),
        (
            "int f(int a, int b, int c, int d, int e, int f, int g, int h, int i) { return 1; }\nint main(void) { }",
            "1:63: eight parameters at most",
        ),
    ];
    for (source, expected) in cases {
        let error = compile(source).expect_err(source);
        assert_eq!(error.lines().next(), Some(expected), "{source}");
    }
}

#[test]
fn the_line_comes_with_the_mistake() {
    let error = compile("int main(void) {\n    int año = 1;\n}\n").unwrap_err();
    assert_eq!(
        error,
        "2:10: this character means nothing here\n    int año = 1;"
    );
    // La columna cuenta letras, no bytes.
    let error = compile("int main(void) {\n    puts(\"año\") }\n").unwrap_err();
    assert_eq!(
        error,
        "2:17: a ; is missing before this\n    puts(\"año\") }"
    );
}

/// Un programa con `count` cosas iguales, para ver qué pasa cuando no caben.
fn repeated(before: &str, each: impl Fn(usize) -> String, count: usize, after: &str) -> String {
    let middle: String = (0..count).map(each).collect();
    format!("{before}{middle}{after}")
}

#[test]
fn what_does_not_fit_is_told() {
    let main = "int main(void) { return 0; }";
    let cases = [
        repeated("int main(void) { int a = ", |_| "(".into(), 200, "1; }"),
        repeated(
            "int main(void) { int a = 1; a = a",
            |_| " + a".into(),
            5000,
            "; }",
        ),
        repeated("int main(void) {", |_| "{".into(), 5000, ""),
        repeated("int main(void) {", |_| "if (1) ".into(), 5000, ";}"),
        repeated("int main(void) { int a = ", |_| "-".into(), 5000, "1; }"),
        repeated("int main(void) { int a = 1; ", |_| "a++;".into(), 9000, "}"),
        repeated(
            "int main(void) {",
            |index| format!("int a{index};"),
            9000,
            "}",
        ),
        repeated("", |index| format!("int a{index};\n"), 9000, main),
        repeated(
            "",
            |index| format!("void f{index}(void) {{ }}\n"),
            9000,
            main,
        ),
        repeated(
            "",
            |index| format!("struct s{index} {{ int a; }};\n"),
            9000,
            main,
        ),
        repeated(
            "struct s {",
            |index| format!("int a{index};\n"),
            9000,
            "};int main(void) { }",
        ),
        repeated(
            "int main(void) { switch (1) {",
            |index| format!("case {index}: "),
            9000,
            ";} }",
        ),
        repeated("int ", |_| "*".into(), 9000, "a; int main(void) { }"),
        repeated("int a", |_| "[1]".into(), 9000, "; int main(void) { }"),
        repeated(
            "int a[] = {",
            |index| format!("{index},"),
            90000,
            "}; int main(void) { }",
        ),
        repeated(
            "int main(void) { puts(\"",
            |_| "long".into(),
            90000,
            "\"); }",
        ),
        repeated(
            "int main(void) { ",
            |index| format!("puts(\"{index}\");"),
            30000,
            "}",
        ),
        "char a[2000000000]; char b[2000000000]; int main(void) { }".into(),
        "int a[2000000000][2000000000]; int main(void) { }".into(),
        "int main(void) { char a[2000000000]; a[0] = 1; }".into(),
        "char a[70000] = {1}; int main(void) { }".into(),
    ];
    for source in cases {
        let start: String = source.chars().take(60).collect();
        let error = compile(&source).expect_err(&start);
        let first = error.lines().next().unwrap_or_default();
        let limits = ["too many", "too long", "too big", "cannot have this size"];
        assert!(limits.iter().any(|limit| first.contains(limit)), "{first}");
    }
}

/// Trozos de C puestos sin orden: da igual lo que salga, pero tiene que salir algo.
#[test]
fn noise_never_breaks_it() {
    let words = [
        "int",
        "char",
        "long",
        "unsigned",
        "struct",
        "enum",
        "typedef",
        "static",
        "const",
        "void",
        "if",
        "else",
        "while",
        "for",
        "do",
        "switch",
        "case",
        "default",
        "break",
        "continue",
        "return",
        "sizeof",
        "main",
        "a",
        "b",
        "s",
        "0",
        "1",
        "-1",
        "9223372036854775807",
        "\"x\"",
        "'c'",
        "(",
        ")",
        "{",
        "}",
        "[",
        "]",
        ";",
        ",",
        ".",
        "->",
        "=",
        "+=",
        "<<=",
        "+",
        "-",
        "*",
        "/",
        "%",
        "&",
        "|",
        "^",
        "~",
        "!",
        "&&",
        "||",
        "?",
        ":",
        "<",
        ">",
        "==",
        "++",
        "--",
        "...",
        "#define N 3\n",
        "\n",
        "printf",
        "é",
        "\"",
        "'",
        "/*",
        "*/",
        "//",
        "\\",
        "#",
        "$",
    ];
    let valid = [
        include_str!("programs/structs.c"),
        include_str!("programs/initial.c"),
        include_str!("programs/control.c"),
        include_str!("programs/pointers.c"),
    ];
    let mut seed = 88_172_645_463_325_252_u64;
    let mut below = move |limit: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 16) as usize % limit
    };
    for round in 0..6000 {
        let source = if round % 2 == 0 {
            let middle: Vec<&str> = (0..below(40)).map(|_| words[below(words.len())]).collect();
            let before = [
                "",
                "int main(void) {",
                "int a, *b; struct s { int a; } s; int main(void) { a = ",
            ];
            format!("{} {}", before[below(3)], middle.join(" "))
        } else {
            // Uno bueno con unas palabras cambiadas.
            let mut parts: Vec<&str> = valid[below(valid.len())].split(' ').collect();
            for _ in 0..below(3) + 1 {
                let at = below(parts.len());
                parts[at] = words[below(words.len())];
            }
            parts.join(" ")
        };
        let _ = compile(&source);
    }
}
