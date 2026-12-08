use serde::Serialize;

use crate::ast::Program;
use crate::diagnostic::Diagnostic;
use crate::interpreter::{State, run_with_observer};
use crate::span::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "event")]
pub enum Event {
    BeforeStatement {
        span: SourceSpan,
    },
    AfterStatement {
        span: SourceSpan,
    },
    VariableChanged {
        name: String,
        old: Option<i64>,
        new: i64,
        span: SourceSpan,
    },
    ConditionEvaluated {
        span: SourceSpan,
        value: bool,
    },
    Finished {
        state: State,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub events: Vec<Event>,
    pub outcome: Result<State, Diagnostic>,
}

pub fn trace(program: &Program, state: State, max_steps: u64) -> Trace {
    let mut events = Vec::new();
    let outcome = run_with_observer(program, state, max_steps, &mut |event| events.push(event));
    Trace { events, outcome }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DEFAULT_MAX_STEPS, parse};

    fn describe(src: &str, trace: &Trace) -> Vec<String> {
        trace
            .events
            .iter()
            .map(|event| match event {
                Event::BeforeStatement { span } => format!("before {}", span.text(src)),
                Event::AfterStatement { span } => format!("after {}", span.text(src)),
                Event::VariableChanged { name, old, new, .. } => {
                    format!("{name}: {old:?} -> {new}")
                }
                Event::ConditionEvaluated { span, value } => {
                    format!("{} is {value}", span.text(src))
                }
                Event::Finished { state } => format!("finished {state:?}"),
            })
            .collect()
    }

    #[test]
    fn records_events_in_execution_order() {
        let src = "begin X := 1; while X > 0 do X := X - 1 end";
        let trace = trace(&parse(src).unwrap(), State::new(), DEFAULT_MAX_STEPS);
        assert_eq!(
            describe(src, &trace),
            [
                "before X := 1; while X > 0 do X := X - 1",
                "before X := 1",
                "X: None -> 1",
                "after X := 1",
                "before while X > 0 do X := X - 1",
                "X > 0 is true",
                "before X := X - 1",
                "X: Some(1) -> 0",
                "after X := X - 1",
                "X > 0 is false",
                "after while X > 0 do X := X - 1",
                "after X := 1; while X > 0 do X := X - 1",
                "finished {\"X\": 0}",
            ]
        );
        assert_eq!(trace.outcome.unwrap()["X"], 0);
    }

    #[test]
    fn if_reports_condition_and_taken_branch_only() {
        let src = "begin if X = 1 then Y := 10 else Y := 20 end";
        let input = State::from([("X".to_owned(), 2)]);
        let trace = trace(&parse(src).unwrap(), input, DEFAULT_MAX_STEPS);
        let lines = describe(src, &trace);
        assert!(lines.contains(&"X = 1 is false".to_owned()));
        assert!(lines.contains(&"Y: None -> 20".to_owned()));
        assert!(!lines.contains(&"before Y := 10".to_owned()));
    }

    #[test]
    fn failed_run_keeps_events_up_to_error_without_finish() {
        let src = "begin X := 1; Y := Z end";
        let trace = trace(&parse(src).unwrap(), State::new(), DEFAULT_MAX_STEPS);
        assert_eq!(
            trace.outcome.as_ref().unwrap_err().message,
            "variable 'Z' is not defined"
        );
        assert_eq!(describe(src, &trace).last().unwrap(), "before Y := Z");
        assert!(
            !trace
                .events
                .iter()
                .any(|e| matches!(e, Event::Finished { .. }))
        );
    }
}
