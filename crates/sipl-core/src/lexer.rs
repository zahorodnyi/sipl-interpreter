use std::fmt;

use crate::diagnostic::Diagnostic;
use crate::span::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Begin,
    End,
    If,
    Then,
    Else,
    While,
    Do,
    Skip,
    Ident(String),
    Number(i64),
    Assign,
    Semicolon,
    Plus,
    Minus,
    Star,
    Eq,
    Gt,
    Or,
    Not,
    LParen,
    RParen,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: SourceSpan,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            TokenKind::Begin => "'begin'",
            TokenKind::End => "'end'",
            TokenKind::If => "'if'",
            TokenKind::Then => "'then'",
            TokenKind::Else => "'else'",
            TokenKind::While => "'while'",
            TokenKind::Do => "'do'",
            TokenKind::Skip => "'skip'",
            TokenKind::Ident(name) => return write!(f, "identifier '{name}'"),
            TokenKind::Number(n) => return write!(f, "number {n}"),
            TokenKind::Assign => "':='",
            TokenKind::Semicolon => "';'",
            TokenKind::Plus => "'+'",
            TokenKind::Minus => "'-'",
            TokenKind::Star => "'*'",
            TokenKind::Eq => "'='",
            TokenKind::Gt => "'>'",
            TokenKind::Or => "'or'",
            TokenKind::Not => "'not'",
            TokenKind::LParen => "'('",
            TokenKind::RParen => "')'",
            TokenKind::Eof => "end of input",
        };
        f.write_str(text)
    }
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut chars = source.char_indices().peekable();

    while let Some((start, c)) = chars.next() {
        let mut end = start + c.len_utf8();
        let kind = match c {
            c if c.is_whitespace() => continue,
            ';' => TokenKind::Semicolon,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '=' => TokenKind::Eq,
            '>' => TokenKind::Gt,
            '∨' => TokenKind::Or,
            '¬' => TokenKind::Not,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            ':' if chars.next_if(|&(_, n)| n == '=').is_some() => {
                end += 1;
                TokenKind::Assign
            }
            ':' => {
                return Err(Diagnostic::new(
                    "expected '=' after ':'",
                    SourceSpan::new(start, end),
                ));
            }
            c if c.is_ascii_digit() => {
                end = consume_while(&mut chars, end, |n| n.is_ascii_digit());
                let span = SourceSpan::new(start, end);
                let value = span
                    .text(source)
                    .parse()
                    .map_err(|_| Diagnostic::new("integer literal is too large", span))?;
                TokenKind::Number(value)
            }
            c if c.is_alphabetic() || c == '_' => {
                end = consume_while(&mut chars, end, |n| {
                    n.is_alphabetic() || n.is_ascii_digit() || n == '_'
                });
                keyword_or_ident(&source[start..end])
            }
            other => {
                return Err(Diagnostic::new(
                    format!("unexpected character '{other}'"),
                    SourceSpan::new(start, end),
                ));
            }
        };
        tokens.push(Token {
            kind,
            span: SourceSpan::new(start, end),
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: SourceSpan::new(source.len(), source.len()),
    });
    Ok(tokens)
}

fn consume_while(
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    mut end: usize,
    pred: impl Fn(char) -> bool,
) -> usize {
    while let Some((i, c)) = chars.next_if(|&(_, c)| pred(c)) {
        end = i + c.len_utf8();
    }
    end
}

fn keyword_or_ident(word: &str) -> TokenKind {
    match word {
        "begin" => TokenKind::Begin,
        "end" => TokenKind::End,
        "if" => TokenKind::If,
        "then" => TokenKind::Then,
        "else" => TokenKind::Else,
        "while" => TokenKind::While,
        "do" => TokenKind::Do,
        "skip" => TokenKind::Skip,
        "or" => TokenKind::Or,
        "not" => TokenKind::Not,
        _ => TokenKind::Ident(word.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::TokenKind::*;
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        tokenize(src).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn tokenizes_course_example() {
        let src = "begin R := 1; while Y > 0 do begin R := R * X; Y := Y - 1 end end";
        let ident = |s: &str| Ident(s.to_owned());
        assert_eq!(
            kinds(src),
            vec![
                Begin,
                ident("R"),
                Assign,
                Number(1),
                Semicolon,
                While,
                ident("Y"),
                Gt,
                Number(0),
                Do,
                Begin,
                ident("R"),
                Assign,
                ident("R"),
                Star,
                ident("X"),
                Semicolon,
                ident("Y"),
                Assign,
                ident("Y"),
                Minus,
                Number(1),
                End,
                End,
                Eof,
            ]
        );
    }

    #[test]
    fn spans_cover_lexemes() {
        let src = "X := 42";
        let tokens = tokenize(src).unwrap();
        let texts: Vec<_> = tokens.iter().map(|t| t.span.text(src)).collect();
        assert_eq!(texts, ["X", ":=", "42", ""]);
    }

    #[test]
    fn accepts_unicode_and_ascii_logic_operators() {
        assert_eq!(kinds("¬ ∨ not or"), vec![Not, Or, Not, Or, Eof]);
    }

    #[test]
    fn keywords_are_case_sensitive() {
        assert_eq!(kinds("Begin"), vec![Ident("Begin".into()), Eof]);
    }

    #[test]
    fn identifiers_may_contain_digits_and_underscores() {
        assert_eq!(
            kinds("x_1 X2"),
            vec![Ident("x_1".into()), Ident("X2".into()), Eof]
        );
    }

    #[test]
    fn identifiers_accept_only_ascii_digits() {
        let err = tokenize("X²").unwrap_err();
        assert_eq!(err.message, "unexpected character '²'");
    }

    #[test]
    fn rejects_unknown_character() {
        let err = tokenize("X := 1 @ 2").unwrap_err();
        assert_eq!(err.message, "unexpected character '@'");
        assert_eq!(err.span, SourceSpan::new(7, 8));
    }

    #[test]
    fn rejects_lone_colon() {
        let err = tokenize("X : 1").unwrap_err();
        assert_eq!(err.message, "expected '=' after ':'");
        assert_eq!(err.span, SourceSpan::new(2, 3));
    }

    #[test]
    fn rejects_overflowing_number() {
        let err = tokenize("X := 99999999999999999999").unwrap_err();
        assert_eq!(err.message, "integer literal is too large");
        assert_eq!(err.span, SourceSpan::new(5, 25));
    }
}
