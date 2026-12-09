use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use serde_json::{Map, Value, json};
use sipl_core::{
    DEFAULT_MAX_STEPS, Diagnostic, Event, ParseTree, SourceSpan, State, derivation, parse, run,
    sem_p, trace,
};

#[derive(Parser)]
#[command(name = "sipl", version, about = "Toolkit for the SIPL language")]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[arg(long, global = true, help = "Print a single JSON object to stdout")]
    json: bool,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Parse a program and print its AST")]
    Parse { file: PathBuf },
    #[command(about = "Check a program for syntax errors")]
    Check { file: PathBuf },
    #[command(about = "Run a program and print the final state")]
    Run(Exec),
    #[command(about = "Run a program and print every execution event")]
    Trace(Exec),
    #[command(about = "Print the semantic term of a program")]
    Term {
        file: PathBuf,
        #[arg(long, help = "Also print every applied NS_* rule")]
        steps: bool,
    },
    #[command(about = "Print the derivation tree of a program")]
    Tree {
        file: PathBuf,
        #[arg(
            long,
            conflicts_with = "json",
            help = "Print the tree in Graphviz DOT format"
        )]
        dot: bool,
    },
}

#[derive(Args)]
struct Exec {
    file: PathBuf,
    #[arg(value_name = "VAR=VALUE", value_parser = parse_binding, help = "Initial variable values")]
    inputs: Vec<(String, i64)>,
    #[arg(long, default_value_t = DEFAULT_MAX_STEPS, help = "Abort after this many statements")]
    max_steps: u64,
}

impl Command {
    fn file(&self) -> &Path {
        match self {
            Command::Parse { file }
            | Command::Check { file }
            | Command::Term { file, .. }
            | Command::Tree { file, .. } => file,
            Command::Run(exec) | Command::Trace(exec) => &exec.file,
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Syntax,
    Runtime,
    Io,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Syntax => "syntax",
            Kind::Runtime => "runtime",
            Kind::Io => "io",
        }
    }

    fn exit_code(self) -> u8 {
        match self {
            Kind::Syntax => 1,
            Kind::Runtime => 3,
            Kind::Io => 4,
        }
    }
}

struct Failure {
    kind: Kind,
    message: String,
    span: Option<SourceSpan>,
}

impl Failure {
    fn from_diagnostic(kind: Kind, diag: Diagnostic) -> Self {
        Self {
            kind,
            message: diag.message,
            span: Some(diag.span),
        }
    }
}

#[derive(Default)]
struct Report {
    fields: Map<String, Value>,
    text: String,
    failure: Option<Failure>,
}

impl Report {
    fn text(text: String) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }

    fn field(mut self, key: &str, value: Value) -> Self {
        self.fields.insert(key.to_owned(), value);
        self
    }

    fn failed(kind: Kind, diag: Diagnostic) -> Self {
        Self {
            failure: Some(Failure::from_diagnostic(kind, diag)),
            ..Self::default()
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let file = cli.command.file();
    let (source, report) = match fs::read_to_string(file) {
        Ok(source) => {
            let report = execute(&cli.command, &source);
            (source, report)
        }
        Err(err) => (
            String::new(),
            Report {
                failure: Some(Failure {
                    kind: Kind::Io,
                    message: format!("cannot read {}: {err}", file.display()),
                    span: None,
                }),
                ..Report::default()
            },
        ),
    };
    print(&report, cli.json, &source, file);
    report
        .failure
        .map_or(ExitCode::SUCCESS, |f| ExitCode::from(f.kind.exit_code()))
}

fn execute(command: &Command, source: &str) -> Report {
    let program = match parse(source) {
        Ok(program) => program,
        Err(diag) => return Report::failed(Kind::Syntax, diag),
    };
    match command {
        Command::Parse { .. } => {
            Report::text(format!("{program:#?}")).field("program", json!(program))
        }
        Command::Tree { dot, .. } => {
            let tree = ParseTree::build(&program, source);
            let text = if *dot {
                tree.to_dot(source)
            } else {
                tree.to_text(source)
            };
            Report::text(text.trim_end().to_owned()).field("tree", json!(tree))
        }
        Command::Term { steps, .. } => {
            let term = sem_p(&program);
            let notation = term.to_string();
            if !steps {
                return Report::text(notation.clone())
                    .field("notation", json!(notation))
                    .field("term", json!(term));
            }
            let steps = derivation(&program, source);
            let mut text: String = steps
                .iter()
                .map(|step| format!("{:<12} {} = {}\n", step.rule, step.lhs, step.rhs))
                .collect();
            text.push('\n');
            text.push_str(&notation);
            Report::text(text)
                .field("notation", json!(notation))
                .field("steps", json!(steps))
                .field("term", json!(term))
        }
        Command::Check { .. } => Report::text("ok".to_owned()),
        Command::Run(exec) => match run(&program, initial_state(exec), exec.max_steps) {
            Ok(state) => Report::text(format_state(&state)).field("state", json!(state)),
            Err(diag) => Report::failed(Kind::Runtime, diag),
        },
        Command::Trace(exec) => {
            let trace = trace(&program, initial_state(exec), exec.max_steps);
            let text = trace
                .events
                .iter()
                .map(|event| format_event(event, source))
                .collect::<Vec<_>>()
                .join("\n");
            let mut report = Report::text(text).field("events", json!(trace.events));
            match trace.outcome {
                Ok(state) => report = report.field("state", json!(state)),
                Err(diag) => report.failure = Some(Failure::from_diagnostic(Kind::Runtime, diag)),
            }
            report
        }
    }
}

fn print(report: &Report, as_json: bool, source: &str, file: &Path) {
    if as_json {
        let mut object = Map::new();
        object.insert("ok".to_owned(), Value::Bool(report.failure.is_none()));
        object.extend(report.fields.clone());
        if let Some(failure) = &report.failure {
            object.insert("error".to_owned(), error_json(failure, source));
        }
        println!("{}", Value::Object(object));
        return;
    }
    if !report.text.is_empty() {
        println!("{}", report.text);
    }
    if let Some(failure) = &report.failure {
        match failure.span {
            Some(span) => eprint!(
                "{}",
                Diagnostic::new(failure.message.clone(), span)
                    .render(source, &file.display().to_string())
            ),
            None => eprintln!("error: {}", failure.message),
        }
    }
}

fn error_json(failure: &Failure, source: &str) -> Value {
    let mut error = json!({ "kind": failure.kind.name(), "message": failure.message });
    if let Some(span) = failure.span {
        let pos = span.start_position(source);
        error["span"] = json!(span);
        error["line"] = json!(pos.line);
        error["column"] = json!(pos.column);
    }
    error
}

fn initial_state(exec: &Exec) -> State {
    exec.inputs.iter().cloned().collect()
}

fn parse_binding(arg: &str) -> Result<(String, i64), String> {
    let (name, value) = arg
        .split_once('=')
        .ok_or_else(|| format!("expected VAR=VALUE, got '{arg}'"))?;
    if name.is_empty() {
        return Err(format!("missing variable name in '{arg}'"));
    }
    let value = value
        .parse()
        .map_err(|_| format!("'{value}' is not an integer"))?;
    Ok((name.to_owned(), value))
}

fn format_state(state: &State) -> String {
    state
        .iter()
        .map(|(name, value)| format!("{name} = {value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_event(event: &Event, source: &str) -> String {
    let at = |span: &SourceSpan| {
        let pos = span.start_position(source);
        format!("{}:{}", pos.line, pos.column)
    };
    let snippet = |span: &SourceSpan| {
        span.text(source)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    match event {
        Event::BeforeStatement { span } => format!("{:<7} enter {}", at(span), snippet(span)),
        Event::AfterStatement { span } => format!("{:<7} leave {}", at(span), snippet(span)),
        Event::VariableChanged {
            name,
            old,
            new,
            span,
        } => {
            let old = old.map_or("undefined".to_owned(), |v| v.to_string());
            format!("{:<7} set   {name} = {new} (was {old})", at(span))
        }
        Event::ConditionEvaluated { span, value } => {
            format!("{:<7} check {} -> {value}", at(span), snippet(span))
        }
        Event::Finished { .. } => "finished".to_owned(),
    }
}
