pub mod diagnostic;
pub mod lexer;
pub mod span;

pub use diagnostic::Diagnostic;
pub use span::SourceSpan;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
