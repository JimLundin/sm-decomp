use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("checks: every rule is a Python command under tools/");
    ExitCode::FAILURE
}
