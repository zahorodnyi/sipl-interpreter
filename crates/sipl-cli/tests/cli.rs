use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn sipl(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sipl"))
        .current_dir(repo(""))
        .args(args)
        .output()
        .unwrap()
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn json(args: &[&str]) -> (i32, Value) {
    let mut args = args.to_vec();
    args.push("--json");
    let output = sipl(&args);
    assert!(output.stderr.is_empty(), "{}", stderr(&output));
    (
        code(&output),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<_> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    keys
}

#[test]
fn prints_version() {
    let output = sipl(&["--version"]);
    assert_eq!(code(&output), 0);
    assert_eq!(
        stdout(&output),
        format!("sipl {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn run_prints_final_state() {
    let output = sipl(&["run", "examples/power.sipl", "X=5", "Y=2"]);
    assert_eq!(code(&output), 0);
    assert_eq!(stdout(&output), "R = 25\nX = 5\nY = 0\n");
}

#[test]
fn run_json_reports_state() {
    let (code, value) = json(&["run", "examples/gcd.sipl", "A=12", "B=18"]);
    assert_eq!(code, 0);
    assert_eq!(keys(&value), ["ok", "state"]);
    assert_eq!(value["ok"], true);
    assert_eq!(value["state"]["G"], 6);
}

#[test]
fn check_accepts_every_example() {
    for name in ["power", "double_factorial", "gcd", "fibonacci"] {
        let output = sipl(&["check", &format!("examples/{name}.sipl")]);
        assert_eq!(code(&output), 0, "{name}");
        assert_eq!(stdout(&output), "ok\n");
    }
}

#[test]
fn syntax_error_exits_with_1_and_points_at_location() {
    let output = sipl(&["check", "grammar/invalid/missing_else.sipl"]);
    assert_eq!(code(&output), 1);
    assert!(output.stdout.is_empty());
    let err = stderr(&output);
    assert!(err.starts_with("error: expected 'else', found 'end'\n"));
    assert!(err.contains("grammar/invalid/missing_else.sipl:3:1"));
}

#[test]
fn syntax_error_json_has_stable_shape() {
    let (code, value) = json(&["run", "grammar/invalid/trailing_semicolon.sipl"]);
    assert_eq!(code, 1);
    assert_eq!(keys(&value), ["error", "ok"]);
    assert_eq!(value["ok"], false);
    let error = &value["error"];
    assert_eq!(keys(error), ["column", "kind", "line", "message", "span"]);
    assert_eq!(error["kind"], "syntax");
    assert_eq!(error["message"], "expected statement, found 'end'");
    assert_eq!(
        (error["line"].as_u64(), error["column"].as_u64()),
        (Some(3), Some(1))
    );
    assert_eq!(keys(&error["span"]), ["end", "start"]);
}

#[test]
fn runtime_error_exits_with_3() {
    let output = sipl(&["run", "examples/power.sipl", "X=5"]);
    assert_eq!(code(&output), 3);
    assert!(stderr(&output).contains("variable 'Y' is not defined"));

    let (code, value) = json(&["run", "examples/power.sipl", "X=5"]);
    assert_eq!(code, 3);
    assert_eq!(value["error"]["kind"], "runtime");
}

#[test]
fn max_steps_stops_long_runs() {
    let (code, value) = json(&[
        "run",
        "examples/fibonacci.sipl",
        "N=50",
        "--max-steps",
        "20",
    ]);
    assert_eq!(code, 3);
    assert_eq!(value["error"]["message"], "step limit of 20 exceeded");
}

#[test]
fn trace_json_lists_events_and_final_state() {
    let (code, value) = json(&["trace", "examples/power.sipl", "X=3", "Y=1"]);
    assert_eq!(code, 0);
    assert_eq!(keys(&value), ["events", "ok", "state"]);
    let events = value["events"].as_array().unwrap();
    assert_eq!(events.first().unwrap()["event"], "BeforeStatement");
    assert_eq!(events.last().unwrap()["event"], "Finished");
    assert_eq!(events.last().unwrap()["state"], value["state"]);
    let change = events
        .iter()
        .find(|e| e["event"] == "VariableChanged" && e["name"] == "R" && e["new"] == 3)
        .unwrap();
    assert_eq!(change["old"], 1);
    assert_eq!(keys(change), ["event", "name", "new", "old", "span"]);
}

#[test]
fn trace_keeps_events_when_run_fails() {
    let (code, value) = json(&["trace", "examples/power.sipl", "X=3"]);
    assert_eq!(code, 3);
    assert_eq!(keys(&value), ["error", "events", "ok"]);
    assert!(!value["events"].as_array().unwrap().is_empty());
}

#[test]
fn trace_text_shows_positions() {
    let output = sipl(&["trace", "examples/power.sipl", "X=2", "Y=0"]);
    assert_eq!(code(&output), 0);
    let text = stdout(&output);
    assert!(text.contains("2:3     set   R = 1 (was undefined)"));
    assert!(text.contains("3:9     check Y > 0 -> false"));
    assert!(text.ends_with("finished\n"));
}

#[test]
fn parse_json_contains_ast_with_spans() {
    let (code, value) = json(&["parse", "grammar/valid/skip.sipl"]);
    assert_eq!(code, 0);
    assert_eq!(value["program"]["body"]["kind"], "Skip");
    assert_eq!(value["program"]["body"]["span"]["start"], 6);
}

#[test]
fn missing_file_exits_with_4() {
    let output = sipl(&["check", "no/such/file.sipl"]);
    assert_eq!(code(&output), 4);
    assert!(stderr(&output).starts_with("error: cannot read no/such/file.sipl"));

    let (code, value) = json(&["check", "no/such/file.sipl"]);
    assert_eq!(code, 4);
    assert_eq!(keys(&value["error"]), ["kind", "message"]);
    assert_eq!(value["error"]["kind"], "io");
}

#[test]
fn invalid_arguments_exit_with_2() {
    assert_eq!(code(&sipl(&["run", "examples/power.sipl", "X=five"])), 2);
    assert_eq!(code(&sipl(&["run", "examples/power.sipl", "=5"])), 2);
    assert_eq!(code(&sipl(&["compile", "examples/power.sipl"])), 2);
}

#[test]
fn tree_prints_derivation_tree() {
    let output = sipl(&["tree", "grammar/valid/assignment.sipl"]);
    assert_eq!(code(&output), 0);
    assert_eq!(
        stdout(&output),
        "Prog [P1] 1:1\n├── 'begin' 1:1\n├── Stm [S1] 1:7\n│   ├── Var 1:7\n│   │   └── 'X' 1:7\n│   ├── ':=' 1:9\n│   └── Aexp [A1] 1:12\n│       └── Num 1:12\n│           └── '42' 1:12\n└── 'end' 1:15\n"
    );
}

#[test]
fn tree_json_and_dot_formats() {
    let (status, value) = json(&["tree", "examples/power.sipl"]);
    assert_eq!(status, 0);
    assert_eq!(keys(&value), ["ok", "tree"]);
    assert_eq!(keys(&value["tree"]), ["children", "label", "rule", "span"]);
    assert_eq!(value["tree"]["rule"], "P1");

    let output = sipl(&["tree", "examples/power.sipl", "--dot"]);
    assert_eq!(code(&output), 0);
    assert!(stdout(&output).starts_with("digraph ParseTree {"));
    assert_eq!(
        code(&sipl(&["tree", "examples/power.sipl", "--dot", "--json"])),
        2
    );
}

#[test]
fn tree_reports_syntax_errors() {
    assert_eq!(code(&sipl(&["tree", "grammar/invalid/missing_do.sipl"])), 1);
}

#[test]
fn term_prints_course_notation() {
    let output = sipl(&["term", "examples/power.sipl"]);
    assert_eq!(code(&output), 0);
    assert_eq!(
        stdout(&output),
        "AS^R(1̅) · WH(S^2(gr, Y⇒, 0̅), AS^R(S^2(mult, R⇒, X⇒)) · AS^Y(S^2(sub, Y⇒, 1̅)))\n"
    );

    let (status, value) = json(&["term", "grammar/valid/skip.sipl"]);
    assert_eq!(status, 0);
    assert_eq!(keys(&value), ["notation", "ok", "term"]);
    assert_eq!(value["notation"], "id");
    assert_eq!(value["term"], "Id");
}

#[test]
fn term_steps_list_applied_rules() {
    let output = sipl(&["term", "grammar/valid/assignment.sipl", "--steps"]);
    assert_eq!(code(&output), 0);
    assert_eq!(
        stdout(&output),
        "NS_Prog      sem_P(begin X := 42 end) = sem_S(X := 42)\n\
         NS_Stm_As    sem_S(X := 42) = AS^X(sem_A(42))\n\
         NS_A_Num     sem_A(42) = 4̅2̅\n\
         \n\
         AS^X(4̅2̅)\n"
    );

    let (status, value) = json(&["term", "examples/power.sipl", "--steps"]);
    assert_eq!(status, 0);
    assert_eq!(keys(&value), ["notation", "ok", "steps", "term"]);
    let first = &value["steps"][0];
    assert_eq!(keys(first), ["lhs", "rhs", "rule", "span"]);
    assert_eq!(first["rule"], "NS_Prog");
}
