//! The repository's source checks that no standard tool holds: the crate plan's rules, the
//! documents' relative links, code the engine holds twice, and the game behaviour a change adds
//! outside a clean round: lines copied from verify or import, new literals in game's production
//! code, and new modules or decisions in game outside its platform. `mechanisms` holds the
//! shared-mechanism list the implementer's export carries to every module of the clean types.

mod changes;
mod clones;
mod copies;
mod crate_rules;
mod doc_links;
mod game_boundary;
mod literals;
mod mechanisms;

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: checks crate-rules\n       checks doc-links [FILE.md...]\n       \
                     checks copies BASE\n       checks clones BASE|--list\n       \
                     checks literals BASE|--write\n       \
                     checks game-boundary BASE|--write\n       checks mechanisms BASE";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [command] if command == "crate-rules" => crate_rules::run(Path::new(".")),
        [command, files @ ..] if command == "doc-links" => doc_links::run(Path::new("."), files),
        [command, flag] if command == "clones" && flag == "--list" => clones::list(Path::new(".")),
        [command, base] if command == "clones" => clones::run(Path::new("."), base),
        [command, base] if command == "copies" => copies::run(Path::new("."), base),
        [command, flag] if command == "literals" && flag == "--write" => {
            literals::write(Path::new("."))
        }
        [command, base] if command == "literals" => literals::run(Path::new("."), base),
        [command, flag] if command == "game-boundary" && flag == "--write" => {
            game_boundary::write(Path::new("."))
        }
        [command, base] if command == "game-boundary" => game_boundary::run(Path::new("."), base),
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
