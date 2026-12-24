//! Los mismos programas, aquí y con gcc: tienen que decir lo mismo y acabar igual.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Run, run, run_with_gcc};

fn compare(name: &str, source: &str) {
    let (ours, theirs) = (run(source), run_with_gcc(source, name));
    for (line, (ours, theirs)) in ours.output.lines().zip(theirs.output.lines()).enumerate() {
        assert_eq!(ours, theirs, "línea {} de lo que escribe {name}", line + 1);
    }
    assert_eq!(ours, theirs, "{name}");
}

macro_rules! programs {
    ($($name:ident)*) => {
        $(
            #[test]
            fn $name() {
                compare(stringify!($name), include_str!(concat!("programs/", stringify!($name), ".c")));
            }
        )*
    };
}

programs! {
    integers control pointers structs initial recursion library formats algorithms registers depth
}

#[test]
fn it_says_hello() {
    let hello = run(
        "#include <stdio.h>\nint main(void) {\n  printf(\"Hello, %s! %d\\n\", \"world\", 42);\n  return 7;\n}\n",
    );
    let expected = Run {
        output: "Hello, world! 42\n".into(),
        code: 7,
    };
    assert_eq!(hello, expected);
}
