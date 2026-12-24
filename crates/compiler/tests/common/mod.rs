//! Una máquina con lo justo para ejecutar un programa en modo usuario: memoria virtual con los
//! permisos que pide el ejecutable, una pila como la que da el núcleo, y las llamadas al sistema
//! hechas desde fuera.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::io::Write;
use std::process::{Command, Stdio};

use c_compiler::Compiler;
use rv64_core::elf::ElfImage;
use rv64_core::machine::{Event, Machine};
use rv64_core::trap::{Exception, Privilege, Trap};

const RAM: u64 = 0x8000_0000;
const PAGE: u64 = 4096;
/// La tabla de arriba, la de en medio y las de abajo, que llegan a 32 MiB.
const TOP: u64 = RAM;
const MIDDLE: u64 = RAM + PAGE;
const BOTTOM: u64 = RAM + 2 * PAGE;
const TABLES: u64 = 16;
const FRAMES: u64 = RAM + (1 << 20);
const PROGRAM: u64 = 0x4000_0000;
const PROGRAM_SIZE: u64 = TABLES * 512 * PAGE;
/// Como la del núcleo. Debajo queda una página sin poner.
const STACK: u64 = 64 * 1024;
const STACK_TOP: u64 = PROGRAM + PROGRAM_SIZE;
const UNTOUCHED: u8 = 0xa5;

#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub output: String,
    pub code: i32,
}

pub struct Computer {
    pub machine: Machine,
    pub output: Vec<u8>,
    pub input: Vec<u8>,
    /// Lo que han pedido dormir, en milisegundos.
    pub slept: u64,
    pub writes: usize,
    /// La terminal ya no recibe nada.
    pub is_deaf: bool,
    /// Cuánto se había escrito cada vez que se ha esperado una tecla.
    pub waits: Vec<usize>,
}

pub enum Pause {
    Exit(i32),
    Fault(Exception, u64),
}

pub fn compile(source: &str) -> Result<Vec<u8>, String> {
    let mut compiler = Box::new(Compiler::new());
    compiler
        .compile(source)
        .map_err(|error| format!("{error}\n{}", error.source))?;
    let mut file = Vec::new();
    let written: Result<(), ()> = compiler.write(source, |bytes| {
        file.extend_from_slice(bytes);
        Ok(())
    });
    written.unwrap();
    Ok(file)
}

fn frame(address: u64) -> u64 {
    FRAMES + (address - PROGRAM)
}

impl Computer {
    pub fn load(file: &[u8], arguments: &str) -> Computer {
        let image = ElfImage::parse(file).unwrap();
        let mut machine = Machine::new((1 << 20) + PROGRAM_SIZE as usize);
        let table = |address: u64| (address >> 12 << 10) | 1;
        let mut entry = |place: u64, value: u64| {
            machine
                .bus
                .write_ram(place, &value.to_le_bytes())
                .expect("la tabla cabe");
        };
        entry(TOP + (PROGRAM >> 30) * 8, table(MIDDLE));
        for index in 0..TABLES {
            entry(MIDDLE + index * 8, table(BOTTOM + index * PAGE));
        }
        let mut map = |address: u64, permissions: u64| {
            let index = (address - PROGRAM) / PAGE;
            // Válida, de usuario, usada y escrita.
            let value = (frame(address) >> 12 << 10) | permissions << 1 | 0b1101_0001;
            entry(BOTTOM + index * 8, value);
        };
        for (segment, permissions) in image.segments.iter().zip(permissions(file)) {
            let end = segment.address + segment.memory_size;
            assert_eq!(segment.address % PAGE, 0);
            assert!(permissions & 0b110 != 0b110, "escribible y ejecutable");
            for address in (segment.address..end).step_by(PAGE as usize) {
                map(address, permissions);
            }
        }
        for address in (STACK_TOP - STACK..STACK_TOP).step_by(PAGE as usize) {
            map(address, 0b011);
        }
        for segment in &image.segments {
            let place = frame(segment.address);
            machine.bus.write_ram(place, segment.data).unwrap();
        }
        let dirt = [UNTOUCHED; STACK as usize];
        machine
            .bus
            .write_ram(frame(STACK_TOP - STACK), &dirt)
            .unwrap();
        // Los argumentos van arriba del todo, como en el núcleo.
        let place = STACK_TOP - 128;
        machine
            .bus
            .write_ram(frame(place), arguments.as_bytes())
            .unwrap();
        let satp = 8 << 60 | TOP >> 12;
        machine
            .hart
            .csrs
            .write(0x180, satp, Privilege::Machine)
            .unwrap();
        // El núcleo no promete nada de los demás registros.
        for register in 1..32 {
            machine
                .hart
                .set_register(register, 0xdead_beef_0000_0000 | register as u64);
        }
        machine.hart.set_register(2, place);
        machine.hart.set_register(10, place);
        machine.hart.set_register(11, arguments.len() as u64);
        machine.hart.pc = image.entry;
        machine.hart.privilege = Privilege::User;
        Computer {
            machine,
            output: Vec::new(),
            input: Vec::new(),
            slept: 0,
            writes: 0,
            is_deaf: false,
            waits: Vec::new(),
        }
    }

    pub fn memory(&self, address: u64, length: usize) -> &[u8] {
        self.machine.bus.ram(frame(address), length).unwrap()
    }

    /// Lo más hondo que ha llegado la pila, en bytes.
    pub fn stack_used(&self) -> usize {
        let stack = self.memory(STACK_TOP - STACK, STACK as usize);
        let untouched = stack.iter().take_while(|byte| **byte == UNTOUCHED).count();
        stack.len() - untouched
    }

    /// Hasta que acabe, falle o dé `budget` pasos.
    pub fn run(&mut self, budget: u64) -> Option<Pause> {
        for _ in 0..budget {
            let Event::Trapped { pc, trap } = self.machine.step() else {
                continue;
            };
            match trap {
                Trap::Exception(Exception::EnvironmentCall(Privilege::User)) => {
                    if let Some(code) = self.system_call() {
                        return Some(Pause::Exit(code));
                    }
                    self.machine.hart.pc = pc + 4;
                    self.machine.hart.privilege = Privilege::User;
                }
                Trap::Exception(exception) => return Some(Pause::Fault(exception, pc)),
                Trap::Interrupt(interrupt) => panic!("interrupción {interrupt:?}"),
            }
        }
        None
    }

    fn system_call(&mut self) -> Option<i32> {
        let argument = |index: usize| self.machine.hart.register(10 + index);
        let (first, second) = (argument(0), argument(1));
        let result = match self.machine.hart.register(17) {
            1 => return Some(first as i32),
            2 if self.is_deaf => (-5_i64) as u64,
            2 => {
                let text = self.memory(first, second as usize).to_vec();
                self.output.extend(text);
                self.writes += 1;
                0
            }
            3 if self.input.is_empty() => {
                self.waits.push(self.output.len());
                0
            }
            3 => {
                self.waits.push(self.output.len());
                let key = self.input.remove(0);
                self.machine.bus.write_ram(frame(first), &[key]).unwrap();
                1
            }
            4 => {
                self.slept += first;
                0
            }
            9 => self.slept,
            other => panic!("llamada {other}"),
        };
        self.machine.hart.set_register(10, result);
        None
    }

    pub fn finish(&mut self) -> Run {
        let code = match self.run(400_000_000) {
            Some(Pause::Exit(code)) => code & 0xff,
            Some(Pause::Fault(exception, pc)) => panic!(
                "{exception:?} en {pc:#x}\n{}",
                String::from_utf8_lossy(&self.output)
            ),
            None => panic!("no acaba"),
        };
        Run {
            output: String::from_utf8(self.output.clone()).unwrap(),
            code,
        }
    }
}

/// Los permisos de cada segmento, con el bit 0 para leer, el 1 para escribir y el 2 para ejecutar.
fn permissions(file: &[u8]) -> Vec<u64> {
    let count = usize::from(file[56]);
    let flags = (0..count).map(|index| u64::from(file[64 + index * 56 + 4]));
    let ours = flags.map(|flags| (flags >> 2 & 1) | (flags & 2) | (flags & 1) << 2);
    ours.collect()
}

pub fn run_with(source: &str, arguments: &str) -> Run {
    let file = match compile(source) {
        Ok(file) => file,
        Err(error) => panic!("no compila: {error}"),
    };
    Computer::load(&file, arguments).finish()
}

pub fn run(source: &str) -> Run {
    run_with(source, "")
}

/// Lo mismo, compilado con gcc y ejecutado en este ordenador. Se le pide lo que aquí es así
/// siempre: `char` sin signo y cuentas que dan la vuelta.
pub fn run_with_gcc(source: &str, name: &str) -> Run {
    let program = std::env::temp_dir().join(format!("c-subset-{}-{name}", std::process::id()));
    let mut gcc = Command::new("gcc")
        .args(["-w", "-O1", "-funsigned-char", "-fwrapv", "-x", "c", "-o"])
        .arg(&program)
        .arg("-")
        .stdin(Stdio::piped())
        .spawn()
        .expect("hace falta gcc");
    let mut stdin = gcc.stdin.take().unwrap();
    stdin.write_all(source.as_bytes()).unwrap();
    drop(stdin);
    assert!(gcc.wait().unwrap().success(), "gcc no lo compila\n{source}");
    let result = Command::new(&program).output().unwrap();
    std::fs::remove_file(&program).unwrap();
    Run {
        output: String::from_utf8(result.stdout).unwrap(),
        code: result.status.code().expect("el de gcc ha fallado"),
    }
}
