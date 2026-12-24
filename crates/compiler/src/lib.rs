//! Un compilador de un C reducido a ejecutables RV64 de Vitrine. Sin memoria dinámica, para que
//! pueda correr dentro de la propia máquina.

#![no_std]

mod arena;
mod ast;
mod declaration;
mod error;
mod expression;
mod generator;
mod image;
mod lexer;
mod library;
mod machine;
mod parser;
mod statement;
mod types;

pub use error::{Error, Message};
pub use image::{LineTable, Summary};
pub use parser::Compiler;
