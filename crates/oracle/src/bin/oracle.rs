use std::num::TryFromIntError;
use std::process::ExitCode;

fn main() -> Result<ExitCode, TryFromIntError> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let status = oracle::cli::main(&arguments);
    Ok(ExitCode::from(u8::try_from(status)?))
}
