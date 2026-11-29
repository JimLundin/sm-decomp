//! The repository's source checks that no standard tool holds: the crate plan's rules, the
//! documents' relative links, and the game behaviour a change adds outside a clean round: lines
//! copied from verify or import, and new literals in game's production code. `volume` is a
//! report beside them: the engine's code lines against its ceiling, which never fails.

mod changes;
mod copies;
mod crate_rules;
mod doc_links;
mod literals;
mod volume;

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: checks crate-rules\n       checks doc-links [FILE.md...]\n       \
                     checks copies BASE\n       checks literals BASE|--write\n       \
                     checks volume [REV]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((command, rest)) = args.split_first()
        && command == "volume"
        && rest.len() <= 1
    {
        return match volume::run(Path::new("."), rest.first().map(String::as_str)) {
            Ok(report) => {
                let _ = std::io::stdout().write_all(report.as_bytes());
                ExitCode::SUCCESS
            }
            Err(error) => {
                let _ = writeln!(std::io::stderr(), "checks: {error}");
                ExitCode::from(2)
            }
        };
    }
    let result = match args.as_slice() {
        [command] if command == "crate-rules" => crate_rules::run(Path::new(".")),
        [command, files @ ..] if command == "doc-links" => doc_links::run(Path::new("."), files),
        [command, base] if command == "copies" => copies::run(Path::new("."), base),
        [command, flag] if command == "literals" && flag == "--write" => {
            literals::write(Path::new("."))
        }
        [command, base] if command == "literals" => literals::run(Path::new("."), base),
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
