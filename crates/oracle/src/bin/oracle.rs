use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(u8::try_from(oracle::cli::main(&arguments)).unwrap_or(2))
}
