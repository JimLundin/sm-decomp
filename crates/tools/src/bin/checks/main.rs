mod changes;
mod copies;
mod literals;
mod mechanisms;

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str =
    "usage: checks copies BASE\n       checks mechanisms BASE";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [command, base] if command == "copies" => copies::run(Path::new("."), base),
        [command, base] if command == "mechanisms" => mechanisms::run(Path::new("."), base),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(findings) if findings.is_empty() => ExitCode::SUCCESS,
        Ok(findings) => {
            let _ = std::io::stdout().write_all(findings.join("\n").as_bytes());
            let _ = writeln!(std::io::stdout());
            ExitCode::FAILURE
        }
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "checks: {error}");
            ExitCode::from(2)
        }
    }
}
