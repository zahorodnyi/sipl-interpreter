use std::fmt::Write;
use std::iter::Peekable;
use std::vec::IntoIter;

use serde::Serialize;

use crate::ast::*;
use crate::lexer::{Token, TokenKind, tokenize};
use crate::span::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ParseTree {
    pub label: String,
    pub rule: Option<&'static str>,
    pub span: SourceSpan,
    pub children: Vec<ParseTree>,
}

impl ParseTree {
    pub fn build(program: &Program, source: &str) -> Self {
        let tokens = tokenize(source).expect("program was parsed from this source");
        let mut builder = Builder {
            source,
            tokens: tokens.into_iter().peekable(),
        };
        builder.program(program)
    }

    pub fn is_terminal(&self) -> bool {
        self.children.is_empty()
    }

    pub fn leaves(&self) -> Vec<&ParseTree> {
        if self.is_terminal() {
            return vec![self];
        }
        self.children.iter().flat_map(ParseTree::leaves).collect()
    }

    pub fn to_text(&self, source: &str) -> String {
        let mut out = String::new();
        self.write_text(source, "", "", &mut out);
        out
    }

    fn write_text(&self, source: &str, head: &str, rest: &str, out: &mut String) {
        let pos = self.span.start_position(source);
        match self.rule {
            Some(rule) => writeln!(
                out,
                "{head}{} [{rule}] {}:{}",
                self.label, pos.line, pos.column
            ),
            None if self.is_terminal() => {
                writeln!(out, "{head}'{}' {}:{}", self.label, pos.line, pos.column)
            }
            None => writeln!(out, "{head}{} {}:{}", self.label, pos.line, pos.column),
        }
        .expect("writing to a String cannot fail");
        for (i, child) in self.children.iter().enumerate() {
            let last = i + 1 == self.children.len();
            let (branch, indent) = if last {
                ("└── ", "    ")
            } else {
                ("├── ", "│   ")
            };
            child.write_text(
                source,
                &format!("{rest}{branch}"),
                &format!("{rest}{indent}"),
                out,
            );
        }
    }

    pub fn to_dot(&self, source: &str) -> String {
        let mut out = String::from("digraph ParseTree {\n  node [fontname=\"Helvetica\"];\n");
        let mut next_id = 0;
        self.write_dot(source, &mut next_id, &mut out);
        out.push_str("}\n");
        out
    }

    fn write_dot(&self, source: &str, next_id: &mut usize, out: &mut String) -> usize {
        let id = *next_id;
        *next_id += 1;
        let pos = self.span.start_position(source);
        let fragment = self
            .span
            .text(source)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let tooltip = escape(&format!("{}:{} {fragment}", pos.line, pos.column));
        let (label, shape) = match self.rule {
            Some(rule) => (format!("{}\\n{rule}", escape(&self.label)), "ellipse"),
            None if self.is_terminal() => (escape(&self.label), "plaintext"),
            None => (escape(&self.label), "ellipse"),
        };
        writeln!(
            out,
            "  n{id} [label=\"{label}\", shape={shape}, tooltip=\"{tooltip}\"];"
        )
        .expect("writing to a String cannot fail");
        for child in &self.children {
            let child_id = child.write_dot(source, next_id, out);
            writeln!(out, "  n{id} -> n{child_id};").expect("writing to a String cannot fail");
        }
        id
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

struct Builder<'s> {
    source: &'s str,
    tokens: Peekable<IntoIter<Token>>,
}

impl Builder<'_> {
    fn leaf(&mut self) -> ParseTree {
        let token = self
            .tokens
            .next()
            .expect("AST and tokens come from the same source");
        ParseTree {
            label: token.span.text(self.source).to_owned(),
            rule: None,
            span: token.span,
            children: Vec::new(),
        }
    }

    fn node(label: &str, rule: Option<&'static str>, children: Vec<ParseTree>) -> ParseTree {
        let span = children[0].span.merge(children[children.len() - 1].span);
        ParseTree {
            label: label.to_owned(),
            rule,
            span,
            children,
        }
    }

    fn program(&mut self, program: &Program) -> ParseTree {
        let begin = self.leaf();
        let body = self.stmt(&program.body);
        Self::node("Prog", Some("P1"), vec![begin, body, self.leaf()])
    }

    fn stmt(&mut self, stmt: &Stmt) -> ParseTree {
        let (rule, children) = match &stmt.kind {
            StmtKind::Assign { value, .. } => {
                let var = Self::node("Var", None, vec![self.leaf()]);
                let assign = self.leaf();
                ("S1", vec![var, assign, self.aexp(value)])
            }
            StmtKind::Seq(first, second) => {
                let first = self.stmt(first);
                let semicolon = self.leaf();
                ("S2", vec![first, semicolon, self.stmt(second)])
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let kw_if = self.leaf();
                let cond = self.bexp(cond);
                let kw_then = self.leaf();
                let then_branch = self.stmt(then_branch);
                let kw_else = self.leaf();
                let else_branch = self.stmt(else_branch);
                (
                    "S3",
                    vec![kw_if, cond, kw_then, then_branch, kw_else, else_branch],
                )
            }
            StmtKind::While { cond, body } => {
                let kw_while = self.leaf();
                let cond = self.bexp(cond);
                let kw_do = self.leaf();
                ("S4", vec![kw_while, cond, kw_do, self.stmt(body)])
            }
            StmtKind::Block(inner) => {
                let begin = self.leaf();
                let inner = self.stmt(inner);
                ("S5", vec![begin, inner, self.leaf()])
            }
            StmtKind::Skip => ("S6", vec![self.leaf()]),
        };
        Self::node("Stm", Some(rule), children)
    }

    fn aexp(&mut self, expr: &AExpr) -> ParseTree {
        let (rule, children) = match &expr.kind {
            AExprKind::Num(_) => ("A1", vec![self.num()]),
            AExprKind::Var(_) => ("A2", vec![Self::node("Var", None, vec![self.leaf()])]),
            AExprKind::Binary { op, lhs, rhs } => {
                let lhs = self.aexp(lhs);
                let operator = self.leaf();
                let rule = match op {
                    AOp::Add => "A3",
                    AOp::Sub => "A4",
                    AOp::Mul => "A5",
                };
                (rule, vec![lhs, operator, self.aexp(rhs)])
            }
            AExprKind::Paren(inner) => {
                let open = self.leaf();
                let inner = self.aexp(inner);
                ("A6", vec![open, inner, self.leaf()])
            }
        };
        Self::node("Aexp", Some(rule), children)
    }

    fn num(&mut self) -> ParseTree {
        let mut literal = self.leaf();
        let digits_follow = matches!(
            self.tokens.peek(),
            Some(Token {
                kind: TokenKind::Number(_),
                ..
            })
        );
        if literal.label == "-" && digits_follow {
            let digits = self.leaf();
            literal.span = literal.span.merge(digits.span);
            literal.label = format!("-{}", digits.label);
        }
        Self::node("Num", None, vec![literal])
    }

    fn bexp(&mut self, expr: &BExpr) -> ParseTree {
        let (rule, children) = match &expr.kind {
            BExprKind::Compare { op, lhs, rhs } => {
                let lhs = self.aexp(lhs);
                let operator = self.leaf();
                let rule = match op {
                    CmpOp::Eq => "B1",
                    CmpOp::Gt => "B2",
                };
                (rule, vec![lhs, operator, self.aexp(rhs)])
            }
            BExprKind::Or(lhs, rhs) => {
                let lhs = self.bexp(lhs);
                let operator = self.leaf();
                ("B3", vec![lhs, operator, self.bexp(rhs)])
            }
            BExprKind::Not(inner) => {
                let operator = self.leaf();
                ("B4", vec![operator, self.bexp(inner)])
            }
            BExprKind::Paren(inner) => {
                let open = self.leaf();
                let inner = self.bexp(inner);
                ("B5", vec![open, inner, self.leaf()])
            }
        };
        Self::node("Bexp", Some(rule), children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn tree(src: &str) -> ParseTree {
        ParseTree::build(&parse(src).unwrap(), src)
    }

    #[test]
    fn renders_course_example_as_text() {
        let src = "begin\n  R := 1;\n  while Y > 0 do\n  begin\n    R := R * X;\n    Y := Y - 1\n  end\nend";
        let expected = "\
Prog [P1] 1:1
├── 'begin' 1:1
├── Stm [S2] 2:3
│   ├── Stm [S1] 2:3
│   │   ├── Var 2:3
│   │   │   └── 'R' 2:3
│   │   ├── ':=' 2:5
│   │   └── Aexp [A1] 2:8
│   │       └── Num 2:8
│   │           └── '1' 2:8
│   ├── ';' 2:9
│   └── Stm [S4] 3:3
│       ├── 'while' 3:3
│       ├── Bexp [B2] 3:9
│       │   ├── Aexp [A2] 3:9
│       │   │   └── Var 3:9
│       │   │       └── 'Y' 3:9
│       │   ├── '>' 3:11
│       │   └── Aexp [A1] 3:13
│       │       └── Num 3:13
│       │           └── '0' 3:13
│       ├── 'do' 3:15
│       └── Stm [S5] 4:3
│           ├── 'begin' 4:3
│           ├── Stm [S2] 5:5
│           │   ├── Stm [S1] 5:5
│           │   │   ├── Var 5:5
│           │   │   │   └── 'R' 5:5
│           │   │   ├── ':=' 5:7
│           │   │   └── Aexp [A5] 5:10
│           │   │       ├── Aexp [A2] 5:10
│           │   │       │   └── Var 5:10
│           │   │       │       └── 'R' 5:10
│           │   │       ├── '*' 5:12
│           │   │       └── Aexp [A2] 5:14
│           │   │           └── Var 5:14
│           │   │               └── 'X' 5:14
│           │   ├── ';' 5:15
│           │   └── Stm [S1] 6:5
│           │       ├── Var 6:5
│           │       │   └── 'Y' 6:5
│           │       ├── ':=' 6:7
│           │       └── Aexp [A4] 6:10
│           │           ├── Aexp [A2] 6:10
│           │           │   └── Var 6:10
│           │           │       └── 'Y' 6:10
│           │           ├── '-' 6:12
│           │           └── Aexp [A1] 6:14
│           │               └── Num 6:14
│           │                   └── '1' 6:14
│           └── 'end' 7:3
└── 'end' 8:1
";
        assert_eq!(tree(src).to_text(src), expected);
    }

    #[test]
    fn leaves_reproduce_program_tokens() {
        let src = "begin if ¬(X = -1) or (Y + 2) > 3 then skip else begin A := (B) end end";
        let leaves: Vec<_> = tree(src).leaves().iter().map(|l| l.label.clone()).collect();
        let tokens: Vec<_> = src.split_whitespace().collect();
        assert_eq!(leaves.concat(), tokens.concat());
    }

    #[test]
    fn node_spans_cover_their_source_fragment() {
        let src = "begin X := (A + 1) * 2 end";
        let root = tree(src);
        assert_eq!(root.span.text(src), src);
        let value = &root.children[1].children[2];
        assert_eq!((value.label.as_str(), value.rule), ("Aexp", Some("A5")));
        assert_eq!(value.span.text(src), "(A + 1) * 2");
        assert_eq!(value.children[0].span.text(src), "(A + 1)");
    }

    #[test]
    fn negative_literal_is_one_leaf() {
        let src = "begin X := - 7 end";
        let num = &tree(src).children[1].children[2].children[0];
        assert_eq!(num.label, "Num");
        assert_eq!(num.children[0].label, "-7");
        assert_eq!(num.children[0].span.text(src), "- 7");
    }

    #[test]
    fn dot_has_one_edge_per_child() {
        let src = "begin while ¬(X = 0) do X := X - 1 end";
        let root = tree(src);
        let dot = root.to_dot(src);
        let nodes = dot.lines().filter(|l| l.contains("[label=")).count();
        let edges = dot.lines().filter(|l| l.contains("->")).count();
        assert!(dot.starts_with("digraph ParseTree {"));
        assert_eq!(edges, nodes - 1);
        assert!(dot.contains("n0 [label=\"Prog\\nP1\", shape=ellipse, tooltip=\"1:1 begin while"));
        assert!(dot.contains("[label=\"¬\", shape=plaintext, tooltip=\"1:13 ¬\"]"));
    }

    #[test]
    fn dot_escapes_quotes() {
        assert_eq!(escape(r#"a "b" \c"#), r#"a \"b\" \\c"#);
    }
}
