use std::fmt;

use serde::Serialize;

use crate::ast::*;
use crate::span::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Term {
    Assign {
        var: String,
        value: Box<Term>,
    },
    Seq(Box<Term>, Box<Term>),
    If {
        cond: Box<Term>,
        then_branch: Box<Term>,
        else_branch: Box<Term>,
    },
    While {
        cond: Box<Term>,
        body: Box<Term>,
    },
    Group(Box<Term>),
    Id,
    Const(i64),
    Denaming(String),
    Superposition {
        op: Op,
        args: Vec<Term>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Op {
    Add,
    Sub,
    Mult,
    Eq,
    Gr,
    Or,
    Neg,
}

impl Op {
    pub fn name(self) -> &'static str {
        match self {
            Op::Add => "add",
            Op::Sub => "sub",
            Op::Mult => "mult",
            Op::Eq => "eq",
            Op::Gr => "gr",
            Op::Or => "or",
            Op::Neg => "neg",
        }
    }
}

pub fn sem_p(program: &Program) -> Term {
    sem_s(&program.body)
}

pub fn sem_s(stmt: &Stmt) -> Term {
    match &stmt.kind {
        StmtKind::Assign { target, value } => Term::Assign {
            var: target.name.clone(),
            value: Box::new(sem_a(value)),
        },
        StmtKind::Seq(first, second) => Term::Seq(Box::new(sem_s(first)), Box::new(sem_s(second))),
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => Term::If {
            cond: Box::new(sem_b(cond)),
            then_branch: Box::new(sem_s(then_branch)),
            else_branch: Box::new(sem_s(else_branch)),
        },
        StmtKind::While { cond, body } => Term::While {
            cond: Box::new(sem_b(cond)),
            body: Box::new(sem_s(body)),
        },
        StmtKind::Block(inner) => Term::Group(Box::new(sem_s(inner))),
        StmtKind::Skip => Term::Id,
    }
}

pub fn sem_a(expr: &AExpr) -> Term {
    match &expr.kind {
        AExprKind::Num(n) => Term::Const(*n),
        AExprKind::Var(name) => Term::Denaming(name.clone()),
        AExprKind::Binary { op, lhs, rhs } => {
            let op = match op {
                AOp::Add => Op::Add,
                AOp::Sub => Op::Sub,
                AOp::Mul => Op::Mult,
            };
            Term::Superposition {
                op,
                args: vec![sem_a(lhs), sem_a(rhs)],
            }
        }
        AExprKind::Paren(inner) => sem_a(inner),
    }
}

pub fn sem_b(expr: &BExpr) -> Term {
    match &expr.kind {
        BExprKind::Compare { op, lhs, rhs } => Term::Superposition {
            op: match op {
                CmpOp::Eq => Op::Eq,
                CmpOp::Gt => Op::Gr,
            },
            args: vec![sem_a(lhs), sem_a(rhs)],
        },
        BExprKind::Or(lhs, rhs) => Term::Superposition {
            op: Op::Or,
            args: vec![sem_b(lhs), sem_b(rhs)],
        },
        BExprKind::Not(inner) => Term::Superposition {
            op: Op::Neg,
            args: vec![sem_b(inner)],
        },
        BExprKind::Paren(inner) => sem_b(inner),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub rule: &'static str,
    pub span: SourceSpan,
    pub lhs: String,
    pub rhs: String,
}

pub fn derivation(program: &Program, source: &str) -> Vec<Step> {
    let mut derivation = Derivation {
        source,
        steps: Vec::new(),
    };
    let rhs = derivation.sem_s(&program.body);
    derivation.push(
        "NS_Prog",
        program.span,
        format!("sem_P({})", derivation.text(program.span)),
        rhs,
    );
    derivation.stmt(&program.body);
    derivation.steps
}

struct Derivation<'s> {
    source: &'s str,
    steps: Vec<Step>,
}

impl Derivation<'_> {
    fn text(&self, span: SourceSpan) -> String {
        span.text(self.source)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn sem_s(&self, stmt: &Stmt) -> String {
        format!("sem_S({})", self.text(stmt.span))
    }

    fn sem_a(&self, expr: &AExpr) -> String {
        format!("sem_A({})", self.text(expr.span))
    }

    fn sem_b(&self, expr: &BExpr) -> String {
        format!("sem_B({})", self.text(expr.span))
    }

    fn push(&mut self, rule: &'static str, span: SourceSpan, lhs: String, rhs: String) {
        self.steps.push(Step {
            rule,
            span,
            lhs,
            rhs,
        });
    }

    fn stmt(&mut self, stmt: &Stmt) {
        let (rule, rhs) = match &stmt.kind {
            StmtKind::Assign { target, value } => (
                "NS_Stm_As",
                format!("AS^{}({})", target.name, self.sem_a(value)),
            ),
            StmtKind::Seq(first, second) => (
                "NS_Stm_Seq",
                format!("{} · {}", self.sem_s(first), self.sem_s(second)),
            ),
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => (
                "NS_Stm_If",
                format!(
                    "IF({}, {}, {})",
                    self.sem_b(cond),
                    self.sem_s(then_branch),
                    self.sem_s(else_branch)
                ),
            ),
            StmtKind::While { cond, body } => (
                "NS_Stm_Wh",
                format!("WH({}, {})", self.sem_b(cond), self.sem_s(body)),
            ),
            StmtKind::Block(inner) => ("NS_Stm_BE", format!("({})", self.sem_s(inner))),
            StmtKind::Skip => ("NS_Stm_skip", "id".to_owned()),
        };
        let lhs = self.sem_s(stmt);
        self.push(rule, stmt.span, lhs, rhs);
        match &stmt.kind {
            StmtKind::Assign { value, .. } => self.aexp(value),
            StmtKind::Seq(first, second) => {
                self.stmt(first);
                self.stmt(second);
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.bexp(cond);
                self.stmt(then_branch);
                self.stmt(else_branch);
            }
            StmtKind::While { cond, body } => {
                self.bexp(cond);
                self.stmt(body);
            }
            StmtKind::Block(inner) => self.stmt(inner),
            StmtKind::Skip => {}
        }
    }

    fn aexp(&mut self, expr: &AExpr) {
        let (rule, rhs) = match &expr.kind {
            AExprKind::Num(n) => ("NS_A_Num", Term::Const(*n).to_string()),
            AExprKind::Var(name) => ("NS_A_Var", format!("{name}⇒")),
            AExprKind::Binary { op, lhs, rhs } => {
                let (rule, name) = match op {
                    AOp::Add => ("NS_A_Add", Op::Add.name()),
                    AOp::Sub => ("NS_A_Sub", Op::Sub.name()),
                    AOp::Mul => ("NS_A_Mult", Op::Mult.name()),
                };
                (
                    rule,
                    format!("S^2({name}, {}, {})", self.sem_a(lhs), self.sem_a(rhs)),
                )
            }
            AExprKind::Paren(inner) => ("NS_A_Par", self.sem_a(inner)),
        };
        let lhs = self.sem_a(expr);
        self.push(rule, expr.span, lhs, rhs);
        match &expr.kind {
            AExprKind::Binary { lhs, rhs, .. } => {
                self.aexp(lhs);
                self.aexp(rhs);
            }
            AExprKind::Paren(inner) => self.aexp(inner),
            AExprKind::Num(_) | AExprKind::Var(_) => {}
        }
    }

    fn bexp(&mut self, expr: &BExpr) {
        let (rule, rhs) = match &expr.kind {
            BExprKind::Compare { op, lhs, rhs } => {
                let (rule, name) = match op {
                    CmpOp::Eq => ("NS_B_eq", Op::Eq.name()),
                    CmpOp::Gt => ("NS_B_gr", Op::Gr.name()),
                };
                (
                    rule,
                    format!("S^2({name}, {}, {})", self.sem_a(lhs), self.sem_a(rhs)),
                )
            }
            BExprKind::Or(lhs, rhs) => (
                "NS_B_or",
                format!("S^2(or, {}, {})", self.sem_b(lhs), self.sem_b(rhs)),
            ),
            BExprKind::Not(inner) => ("NS_B_neg", format!("S^1(neg, {})", self.sem_b(inner))),
            BExprKind::Paren(inner) => ("NS_B_Par", self.sem_b(inner)),
        };
        let lhs = self.sem_b(expr);
        self.push(rule, expr.span, lhs, rhs);
        match &expr.kind {
            BExprKind::Compare { lhs, rhs, .. } => {
                self.aexp(lhs);
                self.aexp(rhs);
            }
            BExprKind::Or(lhs, rhs) => {
                self.bexp(lhs);
                self.bexp(rhs);
            }
            BExprKind::Not(inner) | BExprKind::Paren(inner) => self.bexp(inner),
        }
    }
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f, false)
    }
}

impl Term {
    fn write(&self, f: &mut fmt::Formatter<'_>, as_argument: bool) -> fmt::Result {
        match self {
            Term::Assign { var, value } => {
                write!(f, "AS^{var}(")?;
                value.write(f, true)?;
                f.write_str(")")
            }
            Term::Seq(first, second) => {
                first.write(f, false)?;
                f.write_str(" · ")?;
                second.write(f, false)
            }
            Term::If {
                cond,
                then_branch,
                else_branch,
            } => write_call(f, "IF", &[cond, then_branch, else_branch]),
            Term::While { cond, body } => write_call(f, "WH", &[cond, body]),
            Term::Group(inner) if as_argument => inner.write(f, true),
            Term::Group(inner) => {
                f.write_str("(")?;
                inner.write(f, true)?;
                f.write_str(")")
            }
            Term::Id => f.write_str("id"),
            Term::Const(n) => n
                .to_string()
                .chars()
                .try_for_each(|c| write!(f, "{c}\u{0305}")),
            Term::Denaming(name) => write!(f, "{name}⇒"),
            Term::Superposition { op, args } => {
                write!(f, "S^{}({}", args.len(), op.name())?;
                for arg in args {
                    f.write_str(", ")?;
                    arg.write(f, true)?;
                }
                f.write_str(")")
            }
        }
    }
}

fn write_call(f: &mut fmt::Formatter<'_>, name: &str, args: &[&Term]) -> fmt::Result {
    write!(f, "{name}(")?;
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            f.write_str(", ")?;
        }
        arg.write(f, true)?;
    }
    f.write_str(")")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn term(src: &str) -> String {
        sem_p(&parse(src).unwrap()).to_string()
    }

    #[test]
    fn builds_course_example_term() {
        assert_eq!(
            term("begin R := 1; while Y > 0 do begin R := R * X; Y := Y - 1 end end"),
            "AS^R(1̅) · WH(S^2(gr, Y⇒, 0̅), AS^R(S^2(mult, R⇒, X⇒)) · AS^Y(S^2(sub, Y⇒, 1̅)))"
        );
    }

    #[test]
    fn covers_every_statement_rule() {
        assert_eq!(term("begin skip end"), "id");
        assert_eq!(term("begin X := -3 end"), "AS^X(-̅3̅)");
        assert_eq!(
            term("begin if X = 0 then skip else X := X + 1 end"),
            "IF(S^2(eq, X⇒, 0̅), id, AS^X(S^2(add, X⇒, 1̅)))"
        );
        assert_eq!(term("begin begin skip end; skip end"), "(id) · id");
    }

    #[test]
    fn covers_every_condition_rule() {
        assert_eq!(
            term("begin while ¬(X = 0) ∨ Y > 1 do skip end"),
            "WH(S^2(or, S^1(neg, S^2(eq, X⇒, 0̅)), S^2(gr, Y⇒, 1̅)), id)"
        );
    }

    #[test]
    fn parentheses_follow_structure_not_text() {
        assert_eq!(
            term("begin X := (A + B) * C end"),
            "AS^X(S^2(mult, S^2(add, A⇒, B⇒), C⇒))"
        );
        assert_eq!(term("begin X := ((A)) end"), "AS^X(A⇒)");
    }

    fn steps(src: &str) -> Vec<String> {
        derivation(&parse(src).unwrap(), src)
            .into_iter()
            .map(|step| format!("{} {} = {}", step.rule, step.lhs, step.rhs))
            .collect()
    }

    #[test]
    fn derivation_follows_course_example() {
        let src = "begin R := 1; while Y > 0 do begin R := R * X; Y := Y - 1 end end";
        assert_eq!(
            steps(src)[..6],
            [
                "NS_Prog sem_P(begin R := 1; while Y > 0 do begin R := R * X; Y := Y - 1 end end) = sem_S(R := 1; while Y > 0 do begin R := R * X; Y := Y - 1 end)",
                "NS_Stm_Seq sem_S(R := 1; while Y > 0 do begin R := R * X; Y := Y - 1 end) = sem_S(R := 1) · sem_S(while Y > 0 do begin R := R * X; Y := Y - 1 end)",
                "NS_Stm_As sem_S(R := 1) = AS^R(sem_A(1))",
                "NS_A_Num sem_A(1) = 1̅",
                "NS_Stm_Wh sem_S(while Y > 0 do begin R := R * X; Y := Y - 1 end) = WH(sem_B(Y > 0), sem_S(begin R := R * X; Y := Y - 1 end))",
                "NS_B_gr sem_B(Y > 0) = S^2(gr, sem_A(Y), sem_A(0))",
            ]
        );
        assert_eq!(steps(src).len(), 18);
    }

    #[test]
    fn derivation_uses_every_rule() {
        let src = "begin if ¬(X = 0) ∨ (Y > 1) then begin skip end else X := (X + 1) * 2 - Y end";
        let rules: Vec<_> = derivation(&parse(src).unwrap(), src)
            .into_iter()
            .map(|step| step.rule)
            .collect();
        for rule in [
            "NS_Prog",
            "NS_Stm_If",
            "NS_Stm_BE",
            "NS_Stm_skip",
            "NS_Stm_As",
            "NS_A_Num",
            "NS_A_Var",
            "NS_A_Add",
            "NS_A_Sub",
            "NS_A_Mult",
            "NS_A_Par",
            "NS_B_eq",
            "NS_B_gr",
            "NS_B_or",
            "NS_B_neg",
            "NS_B_Par",
        ] {
            assert!(rules.contains(&rule), "{rule}");
        }
        assert!(steps("begin A := 1; B := 2 end")[1].starts_with("NS_Stm_Seq"));
    }

    #[test]
    fn nested_blocks_keep_grouping_outside_arguments() {
        assert_eq!(
            term("begin begin A := 1; B := 2 end; C := 3 end"),
            "(AS^A(1̅) · AS^B(2̅)) · AS^C(3̅)"
        );
    }
}
