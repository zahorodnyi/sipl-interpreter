use std::fs;
use std::path::Path;

use sipl_core::{DEFAULT_MAX_STEPS, Event, State, parse, run, trace};

type Bindings = &'static [(&'static str, i64)];

const CASES: &[(&str, Bindings, (&str, i64))] = &[
    ("power", &[("X", 5), ("Y", 2)], ("R", 25)),
    ("power", &[("X", 2), ("Y", 10)], ("R", 1024)),
    ("double_factorial", &[("N", 2)], ("R", 8)),
    ("double_factorial", &[("N", 5)], ("R", 3840)),
    ("gcd", &[("A", 12), ("B", 18)], ("G", 6)),
    ("gcd", &[("A", 17), ("B", 5)], ("G", 1)),
    ("fibonacci", &[("N", 1)], ("F", 1)),
    ("fibonacci", &[("N", 10)], ("F", 55)),
];

fn load(name: &str) -> sipl_core::Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(format!("{name}.sipl"));
    parse(&fs::read_to_string(path).unwrap()).unwrap()
}

fn state(pairs: &[(&str, i64)]) -> State {
    pairs.iter().map(|&(k, v)| (k.to_owned(), v)).collect()
}

#[test]
fn examples_compute_expected_results() {
    for &(name, input, (var, expected)) in CASES {
        let result = run(&load(name), state(input), DEFAULT_MAX_STEPS).unwrap();
        assert_eq!(result[var], expected, "{name} on {input:?}");
    }
}

#[test]
fn trace_agrees_with_run() {
    for &(name, input, _) in CASES {
        let program = load(name);
        let final_state = run(&program, state(input), DEFAULT_MAX_STEPS).unwrap();
        let trace = trace(&program, state(input), DEFAULT_MAX_STEPS);
        assert_eq!(trace.outcome.as_ref(), Ok(&final_state), "{name}");
        assert_eq!(
            trace.events.last(),
            Some(&Event::Finished { state: final_state }),
            "{name}"
        );
        let before = trace
            .events
            .iter()
            .filter(|e| matches!(e, Event::BeforeStatement { .. }));
        let after = trace
            .events
            .iter()
            .filter(|e| matches!(e, Event::AfterStatement { .. }));
        assert_eq!(before.count(), after.count(), "{name}");
    }
}

#[test]
fn missing_input_is_reported() {
    let err = run(&load("power"), state(&[("X", 2)]), DEFAULT_MAX_STEPS).unwrap_err();
    assert_eq!(err.message, "variable 'Y' is not defined");
}

#[test]
fn step_limit_applies_to_examples() {
    let err = run(&load("fibonacci"), state(&[("N", 1000)]), 50).unwrap_err();
    assert_eq!(err.message, "step limit of 50 exceeded");
}
