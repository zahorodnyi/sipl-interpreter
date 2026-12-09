use std::fmt;

use crate::span::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    pub span: SourceSpan,
}

impl Diagnostic {
    pub fn new(message: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }

    pub fn render(&self, source: &str, file_name: &str) -> String {
        let pos = self.span.start_position(source);
        let line = source.lines().nth(pos.line - 1).unwrap_or("");
        let width = self
            .span
            .text(source)
            .lines()
            .next()
            .map_or(0, |l| l.chars().count());
        let gutter = pos.line.to_string();
        let pad = " ".repeat(gutter.len());
        format!(
            "error: {msg}\n{pad}--> {file_name}:{line_no}:{col}\n{pad} |\n{gutter} | {line}\n{pad} | {spaces}{carets}\n",
            msg = self.message,
            line_no = pos.line,
            col = pos.column,
            spaces = line
                .chars()
                .take(pos.column - 1)
                .map(|c| if c == '\t' { '\t' } else { ' ' })
                .collect::<String>(),
            carets = "^".repeat(width.max(1)),
        )
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Diagnostic {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_points_at_span() {
        let src = "begin\n  X := @\nend";
        let at = src.find('@').unwrap();
        let diag = Diagnostic::new("unexpected character '@'", SourceSpan::new(at, at + 1));
        assert_eq!(
            diag.render(src, "a.sipl"),
            "error: unexpected character '@'\n --> a.sipl:2:8\n  |\n2 |   X := @\n  |        ^\n"
        );
    }

    #[test]
    fn render_keeps_tabs_before_caret() {
        let src = "begin\n\tX := @\nend";
        let at = src.find('@').unwrap();
        let diag = Diagnostic::new("unexpected character '@'", SourceSpan::new(at, at + 1));
        assert!(diag.render(src, "a.sipl").ends_with("  | \t     ^\n"));
    }

    #[test]
    fn render_handles_end_of_input() {
        let src = "begin X := 1";
        let diag = Diagnostic::new("expected 'end'", SourceSpan::new(src.len(), src.len()));
        assert!(diag.render(src, "a.sipl").contains("a.sipl:1:13"));
    }
}
