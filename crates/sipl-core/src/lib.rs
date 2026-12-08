pub mod ast;
pub mod diagnostic;
pub mod lexer;
pub mod parser;
pub mod span;

pub use ast::Program;
pub use diagnostic::Diagnostic;
pub use parser::parse;
pub use span::SourceSpan;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
