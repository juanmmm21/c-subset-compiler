# c-subset-compiler

A compiler from a subset of C to RV64 executables, written from scratch in Rust. No LLVM, no assembler, no linker, no heap, no unsafe code, no dependencies.

It is the compiler of **Vitrine**, a computer built from scratch to be looked into, and it runs inside it: you write C in its editor, compile it there and run the result.

## What it does

- **C source in, executable out.** One pass per function: parse, choose registers, emit machine code, write the ELF file.
- **Most of everyday C.** All the integer types, pointers, arrays of any dimension, structs, enums, `typedef`, `static`, initial values, every statement except `goto` and every operator.
- **Its own C library**, written in the same subset and compiled with your program. Only what you use goes in, so a "Hello" is about 3.5 KB, `printf` included.
- **Mistakes in plain words**, with their line and column:

  ```text
  3:12: there is nothing called 'totl'
  8:5: a ; is missing before this
  12:9: a pointer goes here, and this is a number
  ```

- **Every instruction knows its line.** The executable carries the source and a table from instructions to lines, always at the same address. Whoever looks at the memory of a running program can tell which line of C it is on.

### What it leaves out

Decimals, unions, `goto`, bit fields, pointers to functions, passing structs by value (they can be assigned), macros with parameters and several files. Functions take up to eight arguments, so `printf` prints seven values at a time. `const` is accepted but not enforced. The reasons are in [decision 0003](docs/decisions/0003-que-c-entiende.md) (in Spanish).

`char` is unsigned, as in every C for RISC-V, and arithmetic that overflows wraps around.

## How it is tested

- **Against gcc.** Eleven programs (SHA-256, quicksort, trees, a calculator, Game of Life, every `printf` format...) are compiled with both. What this compiler makes runs in user mode on [the emulator](https://github.com/juanmmm21/rv64-machine), what gcc makes runs on the host, and output and exit code must match.
- **Against gcc, with invented programs.** A generator writes C with functions, loops, `switch`, mixed types and deep expressions. 160 of them run every time, and `SEEDS=4000 cargo test --test random` runs as many as you want.
- **With mistakes.** 80 wrong programs, each with the exact message and place it must give.
- **With noise.** 6,000 texts made of loose pieces of C or of good programs with changed words: never a panic.
- **On a strict machine.** Code cannot be written, data cannot be executed, the stack is 64 KiB with a missing page below, and registers start full of garbage.

## Using it

```rust
use c_compiler::Compiler;

let mut compiler = Box::new(Compiler::new());
match compiler.compile(source) {
    Ok(summary) => {
        compiler.write(source, |bytes| file.write_all(bytes))?;
        println!("{} bytes of code", summary.code);
    }
    Err(error) => eprintln!("hello.c:{error}\n{}", error.source),
}
```

`Compiler` is all the memory it needs, about 550 KiB. It is `no_std` and can live in static memory. The executable uses the system calls of [rv64-kernel](https://github.com/juanmmm21/rv64-kernel).

To look at a running program, read the memory at `LineTable::ADDRESS`:

```rust
let table = LineTable::parse(&memory)?;
let line = table.line(program_counter);   // None inside the library
```

## Architecture

```text
c-subset-compiler/
├── crates/compiler/
│   ├── library/             the C library, in C
│   ├── src/
│   │   ├── lexer.rs         text to words
│   │   ├── parser.rs        the whole program, function by function
│   │   ├── declaration.rs   types, variables and initial values
│   │   ├── expression.rs    expressions, with their types checked
│   │   ├── statement.rs     if, while, switch...
│   │   ├── ast.rs           the tree of one function
│   │   ├── generator.rs     registers and instructions
│   │   ├── machine.rs       how each RV64 instruction is encoded
│   │   └── image.rs         addresses, the line table and the ELF file
│   └── tests/               gcc, noise, mistakes, and the machine they run on
└── docs/decisions/          why it is the way it is (in Spanish)
```

## Building

```console
$ cargo test    # needs gcc
$ cargo build --target riscv64imac-unknown-none-elf
```

## Related

- [rv64-machine](https://github.com/juanmmm21/rv64-machine): the emulator the programs run on
- [rv64-kernel](https://github.com/juanmmm21/rv64-kernel): the kernel that loads them
- [rv64-userland](https://github.com/juanmmm21/rv64-userland): the programs of the computer, this compiler among them
- [vitrine](https://github.com/juanmmm21/vitrine): the computer, in the browser

## License

MIT. See [LICENSE](LICENSE).
