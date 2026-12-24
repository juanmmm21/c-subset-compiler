//! La biblioteca de C que va con los programas. Está en el mismo C que se compila.

pub(crate) const HEADER: &str = include_str!("../library/header.c");
pub(crate) const SOURCE: &str = include_str!("../library/library.c");

/// Donde empieza todo programa.
pub(crate) const START: &str = "_start";
/// Una llamada al sistema: su número y sus argumentos.
pub(crate) const SYSTEM_CALL: &str = "__system_call";
/// Un puntero a los argumentos que no tienen nombre.
pub(crate) const REST_ARGUMENTS: &str = "__rest_arguments";
/// Copia memoria: la que usa el compilador para los structs.
pub(crate) const COPY: &str = "__copy";
