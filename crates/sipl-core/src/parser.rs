use crate::ast::*;
use crate::diagnostic::Diagnostic;
use crate::lexer::{Token, TokenKind, tokenize};
use crate::span::SourceSpan;

pub fn parse(source: &str) -> Result<Program, Diagnostic> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, pos: 0 };
    let program = parser.program()?;
    parser.expect(TokenKind::Eof)?;
    Ok(program)
}

type PResult<T> = Result<T, Diagnostic>;

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        if token.kind != TokenKind::Eof {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, kind: &TokenKind) -> Option<Token> {
        (&self.peek().kind == kind).then(|| self.advance())
    }

    fn expect(&mut self, kind: TokenKind) -> PResult<Token> {
        self.eat(&kind)
            .ok_or_else(|| self.error(&format!("expected {kind}")))
    }

    fn error(&self, expected: &str) -> Diagnostic {
        let token = self.peek();
        Diagnostic::new(format!("{expected}, found {}", token.kind), token.span)
    }

    fn program(&mut self) -> PResult<Program> {
        let begin = self.expect(TokenKind::Begin)?;
        let body = self.stmt()?;
        let end = self.expect(TokenKind::End)?;
        Ok(Program {
            body,
            span: begin.span.merge(end.span),
        })
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        let mut lhs = self.simple_stmt()?;
        while self.eat(&TokenKind::Semicolon).is_some() {
            let rhs = self.simple_stmt()?;
            lhs = Stmt {
                span: lhs.span.merge(rhs.span),
                kind: StmtKind::Seq(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    fn simple_stmt(&mut self) -> PResult<Stmt> {
        let start = self.peek().span;
        let kind = match self.peek().kind.clone() {
            TokenKind::Ident(name) => {
                let target = Ident {
                    name,
                    span: self.advance().span,
                };
                self.expect(TokenKind::Assign)?;
                StmtKind::Assign {
                    target,
                    value: self.aexpr()?,
                }
            }
            TokenKind::If => {
                self.advance();
                let cond = self.bexpr()?;
                self.expect(TokenKind::Then)?;
                let then_branch = Box::new(self.stmt()?);
                self.expect(TokenKind::Else)?;
                StmtKind::If {
                    cond,
                    then_branch,
                    else_branch: Box::new(self.simple_stmt()?),
                }
            }
            TokenKind::While => {
                self.advance();
                let cond = self.bexpr()?;
                self.expect(TokenKind::Do)?;
                StmtKind::While {
                    cond,
                    body: Box::new(self.simple_stmt()?),
                }
            }
            TokenKind::Begin => {
                self.advance();
                let inner = self.stmt()?;
                self.expect(TokenKind::End)?;
                StmtKind::Block(Box::new(inner))
            }
            TokenKind::Skip => {
                self.advance();
                StmtKind::Skip
            }
            _ => return Err(self.error("expected statement")),
        };
        Ok(Stmt {
            kind,
            span: start.merge(self.prev_span()),
        })
    }

    fn prev_span(&self) -> SourceSpan {
        self.tokens[self.pos - 1].span
    }

    fn aexpr(&mut self) -> PResult<AExpr> {
        let mut lhs = self.term()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => AOp::Add,
                TokenKind::Minus => AOp::Sub,
                _ => return Ok(lhs),
            };
            self.advance();
            lhs = binary(op, lhs, self.term()?);
        }
    }

    fn term(&mut self) -> PResult<AExpr> {
        let mut lhs = self.factor()?;
        while self.eat(&TokenKind::Star).is_some() {
            lhs = binary(AOp::Mul, lhs, self.factor()?);
        }
        Ok(lhs)
    }

    fn factor(&mut self) -> PResult<AExpr> {
        let start = self.peek().span;
        let kind = match self.peek().kind.clone() {
            TokenKind::Number(n) => {
                self.advance();
                AExprKind::Num(n)
            }
            TokenKind::Minus => {
                let minus = self.advance().span;
                match self.peek() {
                    &Token {
                        kind: TokenKind::Number(n),
                        span,
                    } if span.start == minus.end => {
                        self.advance();
                        AExprKind::Num(-n)
                    }
                    _ => return Err(self.error("expected number immediately after '-'")),
                }
            }
            TokenKind::Ident(name) => {
                self.advance();
                AExprKind::Var(name)
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.aexpr()?;
                self.expect(TokenKind::RParen)?;
                AExprKind::Paren(Box::new(inner))
            }
            _ => return Err(self.error("expected arithmetic expression")),
        };
        Ok(AExpr {
            kind,
            span: start.merge(self.prev_span()),
        })
    }

    fn bexpr(&mut self) -> PResult<BExpr> {
        let mut lhs = self.bfactor()?;
        while self.eat(&TokenKind::Or).is_some() {
            let rhs = self.bfactor()?;
            lhs = BExpr {
                span: lhs.span.merge(rhs.span),
                kind: BExprKind::Or(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    fn bfactor(&mut self) -> PResult<BExpr> {
        let start = self.peek().span;
        let kind = match self.peek().kind {
            TokenKind::Not => {
                self.advance();
                BExprKind::Not(Box::new(self.bfactor()?))
            }
            TokenKind::LParen => {
                let saved = self.pos;
                match self.comparison() {
                    Ok(kind) => kind,
                    Err(as_comparison) => {
                        self.pos = saved;
                        self.advance();
                        let inner = self
                            .bexpr()
                            .map_err(|as_paren| furthest(as_comparison, as_paren))?;
                        self.expect(TokenKind::RParen)?;
                        BExprKind::Paren(Box::new(inner))
                    }
                }
            }
            _ => self.comparison()?,
        };
        Ok(BExpr {
            kind,
            span: start.merge(self.prev_span()),
        })
    }

    fn comparison(&mut self) -> PResult<BExprKind> {
        let lhs = self.aexpr()?;
        let op = match self.peek().kind {
            TokenKind::Eq => CmpOp::Eq,
            TokenKind::Gt => CmpOp::Gt,
            _ => return Err(self.error("expected '=' or '>'")),
        };
        self.advance();
        Ok(BExprKind::Compare {
            op,
            lhs,
            rhs: self.aexpr()?,
        })
    }
}

fn binary(op: AOp, lhs: AExpr, rhs: AExpr) -> AExpr {
    AExpr {
        span: lhs.span.merge(rhs.span),
        kind: AExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
    }
}

fn furthest(a: Diagnostic, b: Diagnostic) -> Diagnostic {
    if b.span.start > a.span.start { b } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(src: &str) -> StmtKind {
        parse(src).unwrap().body.kind
    }

    fn assigned(src: &str) -> AExpr {
        match body(&format!("begin X := {src} end")) {
            StmtKind::Assign { value, .. } => value,
            other => panic!("expected assignment, got {other:?}"),
        }
    }

    fn condition(src: &str) -> BExpr {
        match body(&format!("begin while {src} do skip end")) {
            StmtKind::While { cond, .. } => cond,
            other => panic!("expected while, got {other:?}"),
        }
    }

    fn error(src: &str) -> (String, &str) {
        let err = parse(src).unwrap_err();
        (err.message, err.span.text(src))
    }

    #[test]
    fn parses_course_example() {
        let src = "begin\n  R := 1;\n  while Y > 0 do\n  begin\n    R := R * X;\n    Y := Y - 1\n  end\nend";
        let program = parse(src).unwrap();
        assert_eq!(program.span.text(src), src);
        let StmtKind::Seq(first, second) = program.body.kind else {
            panic!("expected sequence");
        };
        assert_eq!(first.span.text(src), "R := 1");
        let StmtKind::While { cond, body } = second.kind else {
            panic!("expected while");
        };
        assert_eq!(cond.span.text(src), "Y > 0");
        assert!(matches!(body.kind, StmtKind::Block(_)));
        assert!(body.span.text(src).starts_with("begin") && body.span.text(src).ends_with("end"));
    }

    #[test]
    fn sequence_is_left_associative_and_binds_looser_than_while() {
        let StmtKind::Seq(first, last) = body("begin while X > 0 do X := X - 1; skip; skip end")
        else {
            panic!("expected sequence");
        };
        let StmtKind::Seq(while_stmt, _) = first.kind else {
            panic!("expected nested sequence on the left");
        };
        assert!(matches!(while_stmt.kind, StmtKind::While { .. }));
        assert!(matches!(last.kind, StmtKind::Skip));
    }

    #[test]
    fn then_branch_may_be_a_sequence_but_else_binds_tighter() {
        let StmtKind::Seq(first, _) =
            body("begin if X > 0 then X := 1; Y := 2 else skip; skip end")
        else {
            panic!("expected sequence");
        };
        let StmtKind::If { then_branch, .. } = first.kind else {
            panic!("expected if");
        };
        assert!(matches!(then_branch.kind, StmtKind::Seq(..)));
    }

    #[test]
    fn multiplication_binds_tighter_and_subtraction_is_left_associative() {
        let src = "begin X := 1 - 2 - 3 * 4 end";
        let AExprKind::Binary {
            op: AOp::Sub,
            lhs,
            rhs,
        } = assigned("1 - 2 - 3 * 4").kind
        else {
            panic!("expected subtraction at the root");
        };
        assert!(matches!(lhs.kind, AExprKind::Binary { op: AOp::Sub, .. }));
        assert!(matches!(rhs.kind, AExprKind::Binary { op: AOp::Mul, .. }));
        assert_eq!(rhs.span.text(src), "3 * 4");
    }

    #[test]
    fn negative_literal_is_a_number() {
        assert_eq!(assigned("-5").kind, AExprKind::Num(-5));
        let AExprKind::Binary { rhs, .. } = assigned("X - -1").kind else {
            panic!("expected binary");
        };
        assert_eq!(rhs.kind, AExprKind::Num(-1));
    }

    #[test]
    fn parenthesis_in_condition_may_open_arithmetic_or_boolean() {
        assert!(matches!(
            condition("(X + 1) > 2").kind,
            BExprKind::Compare { .. }
        ));
        assert!(matches!(
            condition("(X > 1) ∨ X = 0").kind,
            BExprKind::Or(..)
        ));
        let BExprKind::Not(inner) = condition("¬(X = 1 ∨ X > 5)").kind else {
            panic!("expected negation");
        };
        assert!(matches!(inner.kind, BExprKind::Paren(_)));
    }

    #[test]
    fn reports_missing_else() {
        assert_eq!(
            error("begin if X > 0 then skip end"),
            ("expected 'else', found 'end'".into(), "end")
        );
    }

    #[test]
    fn reports_trailing_semicolon() {
        assert_eq!(
            error("begin X := 1; end"),
            ("expected statement, found 'end'".into(), "end")
        );
    }

    #[test]
    fn reports_missing_end() {
        assert_eq!(
            error("begin skip"),
            ("expected 'end', found end of input".into(), "")
        );
    }

    #[test]
    fn reports_tokens_after_program() {
        assert_eq!(
            error("begin skip end skip"),
            ("expected end of input, found 'skip'".into(), "skip")
        );
    }

    #[test]
    fn reports_unsupported_negated_variable() {
        assert_eq!(
            error("begin X := -Y end"),
            (
                "expected number immediately after '-', found identifier 'Y'".into(),
                "Y"
            )
        );
    }

    #[test]
    fn rejects_space_inside_negative_literal() {
        assert_eq!(
            error("begin X := - 7 end"),
            (
                "expected number immediately after '-', found number 7".into(),
                "7"
            )
        );
        assert_eq!(assigned("1 - 7").span.text("begin X := 1 - 7 end"), "1 - 7");
    }

    #[test]
    fn reports_deepest_error_inside_parenthesis() {
        assert_eq!(
            error("begin while (X > ) do skip end"),
            ("expected arithmetic expression, found ')'".into(), ")")
        );
    }

    #[test]
    fn propagates_lexer_errors() {
        assert_eq!(
            error("begin X := 1 % 2 end"),
            ("unexpected character '%'".into(), "%")
        );
    }
}
