pub mod ast;
pub mod diagnostic;
pub mod interpreter;
pub mod lexer;
pub mod parser;
pub mod span;

pub use ast::Program;
pub use diagnostic::Diagnostic;
pub use interpreter::{DEFAULT_MAX_STEPS, State, run};
pub use parser::parse;
pub use span::SourceSpan;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
