mod engine_size;

use std::io::Write;
use std::process::ExitCode;

fn usage() -> String {
    format!(
        "usage: {}\n       {}",
        engine_size::USAGE,
        verify::report::USAGE
    )
}

fn run(args: &[String]) -> Result<String, String> {
    match args {
        [command, rest @ ..] if command == "engine-size" => engine_size::run(rest),
        [command, rest @ ..] if command == "report" => verify::report::run(rest),
        _ => Err(usage()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(report) => {
            let written = std::io::stdout().lock().write_all(report.as_bytes());
            if written.is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            let _ = writeln!(std::io::stderr().lock(), "tools: {message}");
            ExitCode::FAILURE
        }
    }
}
