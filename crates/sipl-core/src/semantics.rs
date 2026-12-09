use std::fmt;

use serde::Serialize;

use crate::ast::*;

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

    #[test]
    fn nested_blocks_keep_grouping_outside_arguments() {
        assert_eq!(
            term("begin begin A := 1; B := 2 end; C := 3 end"),
            "(AS^A(1̅) · AS^B(2̅)) · AS^C(3̅)"
        );
    }
}
