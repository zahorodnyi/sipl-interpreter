use std::collections::BTreeMap;

use crate::ast::*;
use crate::diagnostic::Diagnostic;
use crate::span::SourceSpan;
use crate::trace::Event;

pub const DEFAULT_MAX_STEPS: u64 = 1_000_000;

pub type State = BTreeMap<String, i64>;

pub fn run(program: &Program, state: State, max_steps: u64) -> Result<State, Diagnostic> {
    run_with_observer(program, state, max_steps, &mut |_| {})
}

pub fn run_with_observer(
    program: &Program,
    state: State,
    max_steps: u64,
    observer: &mut dyn FnMut(Event),
) -> Result<State, Diagnostic> {
    let mut machine = Machine {
        state,
        steps: 0,
        max_steps,
        observer,
    };
    machine.exec(&program.body)?;
    (machine.observer)(Event::Finished {
        state: machine.state.clone(),
    });
    Ok(machine.state)
}

struct Machine<'a> {
    state: State,
    steps: u64,
    max_steps: u64,
    observer: &'a mut dyn FnMut(Event),
}

impl Machine<'_> {
    fn exec(&mut self, stmt: &Stmt) -> Result<(), Diagnostic> {
        self.tick(stmt.span)?;
        (self.observer)(Event::BeforeStatement { span: stmt.span });
        match &stmt.kind {
            StmtKind::Assign { target, value } => {
                let new = self.eval_a(value)?;
                let old = self.state.insert(target.name.clone(), new);
                (self.observer)(Event::VariableChanged {
                    name: target.name.clone(),
                    old,
                    new,
                    span: stmt.span,
                });
            }
            StmtKind::Seq(first, second) => {
                self.exec(first)?;
                self.exec(second)?;
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                if self.condition(cond)? {
                    self.exec(then_branch)?;
                } else {
                    self.exec(else_branch)?;
                }
            }
            StmtKind::While { cond, body } => {
                while self.condition(cond)? {
                    self.exec(body)?;
                }
            }
            StmtKind::Block(inner) => self.exec(inner)?,
            StmtKind::Skip => {}
        }
        (self.observer)(Event::AfterStatement { span: stmt.span });
        Ok(())
    }

    fn condition(&mut self, cond: &BExpr) -> Result<bool, Diagnostic> {
        let value = self.eval_b(cond)?;
        (self.observer)(Event::ConditionEvaluated {
            span: cond.span,
            value,
        });
        Ok(value)
    }

    fn tick(&mut self, span: SourceSpan) -> Result<(), Diagnostic> {
        if self.steps == self.max_steps {
            return Err(Diagnostic::new(
                format!("step limit of {} exceeded", self.max_steps),
                span,
            ));
        }
        self.steps += 1;
        Ok(())
    }

    fn eval_a(&self, expr: &AExpr) -> Result<i64, Diagnostic> {
        match &expr.kind {
            AExprKind::Num(n) => Ok(*n),
            AExprKind::Var(name) => self.state.get(name).copied().ok_or_else(|| {
                Diagnostic::new(format!("variable '{name}' is not defined"), expr.span)
            }),
            AExprKind::Binary { op, lhs, rhs } => {
                let (l, r) = (self.eval_a(lhs)?, self.eval_a(rhs)?);
                let result = match op {
                    AOp::Add => l.checked_add(r),
                    AOp::Sub => l.checked_sub(r),
                    AOp::Mul => l.checked_mul(r),
                };
                result.ok_or_else(|| Diagnostic::new("integer overflow", expr.span))
            }
            AExprKind::Paren(inner) => self.eval_a(inner),
        }
    }

    fn eval_b(&self, expr: &BExpr) -> Result<bool, Diagnostic> {
        match &expr.kind {
            BExprKind::Compare { op, lhs, rhs } => {
                let (l, r) = (self.eval_a(lhs)?, self.eval_a(rhs)?);
                Ok(match op {
                    CmpOp::Eq => l == r,
                    CmpOp::Gt => l > r,
                })
            }
            BExprKind::Or(lhs, rhs) => {
                let (l, r) = (self.eval_b(lhs)?, self.eval_b(rhs)?);
                Ok(l || r)
            }
            BExprKind::Not(inner) => Ok(!self.eval_b(inner)?),
            BExprKind::Paren(inner) => self.eval_b(inner),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn exec(src: &str, input: &[(&str, i64)]) -> Result<State, Diagnostic> {
        let program = parse(src).unwrap();
        let state = input.iter().map(|&(k, v)| (k.to_owned(), v)).collect();
        run(&program, state, DEFAULT_MAX_STEPS)
    }

    fn final_state(src: &str, input: &[(&str, i64)]) -> Vec<(String, i64)> {
        exec(src, input).unwrap().into_iter().collect()
    }

    fn expected(pairs: &[(&str, i64)]) -> Vec<(String, i64)> {
        pairs.iter().map(|&(k, v)| (k.to_owned(), v)).collect()
    }

    #[test]
    fn computes_power_from_course_example() {
        let src = "begin R := 1; while Y > 0 do begin R := R * X; Y := Y - 1 end end";
        assert_eq!(
            final_state(src, &[("X", 5), ("Y", 2)]),
            expected(&[("R", 25), ("X", 5), ("Y", 0)])
        );
    }

    #[test]
    fn chooses_branch_by_condition() {
        let src = "begin if X > Y then M := X else M := Y end";
        assert_eq!(exec(src, &[("X", 3), ("Y", 7)]).unwrap()["M"], 7);
        assert_eq!(exec(src, &[("X", 9), ("Y", 7)]).unwrap()["M"], 9);
    }

    #[test]
    fn evaluates_boolean_operators() {
        let src = "begin if ¬(X = 0) ∨ X > 5 then R := 1 else R := 0 end";
        assert_eq!(exec(src, &[("X", 0)]).unwrap()["R"], 0);
        assert_eq!(exec(src, &[("X", 2)]).unwrap()["R"], 1);
    }

    #[test]
    fn respects_precedence_and_negative_literals() {
        let src = "begin X := (1 + 2) * 3 - 2 * -4 - 1 end";
        assert_eq!(exec(src, &[]).unwrap()["X"], 16);
    }

    #[test]
    fn skip_keeps_state() {
        assert_eq!(
            final_state("begin skip end", &[("A", 1)]),
            expected(&[("A", 1)])
        );
    }

    #[test]
    fn reports_undefined_variable() {
        let src = "begin X := Y + 1 end";
        let err = exec(src, &[]).unwrap_err();
        assert_eq!(err.message, "variable 'Y' is not defined");
        assert_eq!(err.span.text(src), "Y");
    }

    #[test]
    fn or_is_strict_in_both_operands() {
        let err = exec("begin if 1 > 0 ∨ Z > 0 then skip else skip end", &[]).unwrap_err();
        assert_eq!(err.message, "variable 'Z' is not defined");
    }

    #[test]
    fn reports_overflow() {
        let src = "begin X := X * 2 end";
        let err = exec(src, &[("X", i64::MAX)]).unwrap_err();
        assert_eq!(err.message, "integer overflow");
        assert_eq!(err.span.text(src), "X * 2");
    }

    #[test]
    fn stops_infinite_loop_at_step_limit() {
        let program = parse("begin while 1 > 0 do skip end").unwrap();
        let err = run(&program, State::new(), 100).unwrap_err();
        assert_eq!(err.message, "step limit of 100 exceeded");
    }

    #[test]
    fn program_within_limit_completes() {
        let program = parse("begin skip; skip end").unwrap();
        assert!(run(&program, State::new(), 3).is_ok());
        assert!(run(&program, State::new(), 2).is_err());
    }
}
