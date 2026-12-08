use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--version" | "-V") => {
            println!("sipl {}", sipl_core::VERSION);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: sipl --version");
            ExitCode::from(2)
        }
    }
}
