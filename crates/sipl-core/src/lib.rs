pub mod ast;
pub mod diagnostic;
pub mod interpreter;
pub mod lexer;
pub mod parse_tree;
pub mod parser;
pub mod semantics;
pub mod span;
pub mod trace;

pub use ast::Program;
pub use diagnostic::Diagnostic;
pub use interpreter::{DEFAULT_MAX_STEPS, State, run, run_with_observer};
pub use parse_tree::ParseTree;
pub use parser::parse;
pub use semantics::{Term, sem_p};
pub use span::SourceSpan;
pub use trace::{Event, Trace, trace};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
