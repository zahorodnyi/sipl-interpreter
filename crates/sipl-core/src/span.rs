use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct SourceSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl SourceSpan {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn merge(self, other: SourceSpan) -> Self {
        Self::new(self.start.min(other.start), self.end.max(other.end))
    }

    pub fn text(self, source: &str) -> &str {
        &source[self.start..self.end]
    }

    pub fn start_position(self, source: &str) -> Position {
        Position::at(source, self.start)
    }
}

impl Position {
    pub fn at(source: &str, offset: usize) -> Self {
        let before = &source[..offset];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        Self {
            line: before.matches('\n').count() + 1,
            column: before[line_start..].chars().count() + 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_one_based_and_count_chars() {
        let src = "begin\n  ¬X := 1\nend";
        assert_eq!(Position::at(src, 0), Position { line: 1, column: 1 });
        let x = src.find('X').unwrap();
        assert_eq!(Position::at(src, x), Position { line: 2, column: 4 });
        assert_eq!(
            Position::at(src, src.len()),
            Position { line: 3, column: 4 }
        );
    }

    #[test]
    fn merge_covers_both_spans() {
        let span = SourceSpan::new(4, 6).merge(SourceSpan::new(1, 3));
        assert_eq!(span, SourceSpan::new(1, 6));
        assert_eq!(span.text("abcdefg"), "bcdef");
    }
}
