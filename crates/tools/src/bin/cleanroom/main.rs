mod export;
mod import;
mod launch;
mod lexicon;
mod process;
mod refusal;
mod rules;
mod run;
mod salted;
mod scan;

#[cfg(test)]
#[path = "../../../tests/cleanroom_binary/routes.rs"]
mod routes;

use std::fmt::Write as _;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::ExitCode;

use lexicon::Lexicon;

const USAGE: &str = "usage: cleanroom export [--commit COMMIT] [--review] DOMAIN BRIEF\n       \
                     cleanroom launch [--commit COMMIT] [--review] DOMAIN BRIEF\n       \
                     cleanroom run NAME [BRIEF]\n       \
                     cleanroom run --probe NAME\n       \
                     cleanroom import NAME\n       \
                     cleanroom test";

const DEFAULT_LEXICON: &str = "tools/cleanroom/scan_lexicon";

fn read(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| format!("stdin: {e}"))?;
        return Ok(s);
    }
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn vocabulary(root: &Path) -> Result<Lexicon, String> {
    Lexicon::load(&root.join(DEFAULT_LEXICON))
}

fn scan_text(repo: &Path, name: &str, text: &str) -> Result<String, String> {
    let lex = vocabulary(repo)?;
    let mut findings = Vec::new();
    scan::file(&lex, name, text, &mut findings);
    let mut out = String::new();
    for f in &findings {
        let _ = writeln!(out, "{}:{}: {}: {}", f.path, f.line, f.class, f.detail);
    }
    Ok(out)
}

fn export_args(args: &[String]) -> Result<(export::Export<'_>, &Path), String> {
    let mut commit = "HEAD";
    let mut role = export::Role::Implementer;
    let mut rest = args;
    loop {
        match rest {
            [flag, value, tail @ ..] if flag == "--commit" => {
                commit = value;
                rest = tail;
            }
            [flag, tail @ ..] if flag == "--review" => {
                role = export::Role::Reviewer;
                rest = tail;
            }
            _ => break,
        }
    }
    let [domain, brief] = rest else {
        return Err(USAGE.to_owned());
    };
    Ok((
        export::Export {
            domain,
            commit,
            role,
        },
        Path::new(brief),
    ))
}

fn run_export(args: &[String]) -> Result<(String, bool), String> {
    let (export, brief) = export_args(args)?;
    Ok((export.write(brief)?, false))
}

fn run_launch(args: &[String]) -> Result<(String, bool), String> {
    let (export, brief) = export_args(args)?;
    launch::launch(&export, brief)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [command, rest @ ..] if command == "export" => run_export(rest),
        [command, rest @ ..] if command == "launch" => run_launch(rest),
        [command, flag, name] if command == "run" && flag == "--probe" => run::probe(name),
        [command, name] if command == "run" => run::run(name, None),
        [command, name, brief] if command == "run" => run::run(name, Some(Path::new(brief))),
        [command, name] if command == "import" => import::run(name),
        [command] if command == "test" => run::test(),
        [command, lane] if command == "--relay-names" => {
            read("-").and_then(|r| run::names(&r, Path::new("."), Path::new(lane)))
        }
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok((out, failed)) => {
            let _ = std::io::stdout().write_all(out.as_bytes());
            if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "{e}");
            ExitCode::from(2)
        }
    }
}
