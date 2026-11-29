//! The clean room's scans (MODEL §5, "The clean room is enforced by construction").
//!
//! `cleanroom scan [--lexicon DIR] [--allow FILE] PATH...`: checks 1 to 3 on files, directories
//! (recursively) or `-` (standard input, for commit messages and briefs). Exit 1 on a finding.
//!
//! `cleanroom mirror [--lexicon DIR] SPEC DECODE MODEL...`: check 4, on a spec, its decode notes
//! (or `-` for none) and the model's Rust files or directories.
//!
//! `cleanroom names LANE`: the name scan `cleanroom test` asks the relay for, run outside the box
//! on the files a TOML request on standard input holds, each against its text at the export's
//! first commit as LANE's baseline holds it. It prints each file's new hits' count and line
//! numbers, never the words, and the bytes of its lines the baseline doesn't hold.
//!
//! `cleanroom lexicon LOGS_DIR... -- WORDS ROUTES`: the observer side, from the repository root.
//! Rebuilds `tools/cleanroom/scan_lexicon` with a fresh salt from the bank logs (every `.txt`
//! under each `LOGS_DIR`), `verify`'s decoders and sources, `data`'s pose list, the decode notes,
//! a file of distinctive single words and a file of route markers, both kept outside the
//! repository. Nothing it reads is written out unhashed.

mod export;
mod import;
mod json;
mod launch;
mod lexicon;
mod mirror;
mod process;
mod refusal;
mod rules;
mod run;
mod salted;
mod scan;
mod text;

#[cfg(test)]
#[path = "../../../tests/cleanroom_binary/routes.rs"]
mod routes;

use std::fmt::Write as _;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use lexicon::{Lexicon, Plain};
use scan::{Allow, Class, Finding};

const USAGE: &str = "usage: cleanroom export [--commit COMMIT] [--review] DOMAIN BRIEF\n       \
                     cleanroom launch [--commit COMMIT] [--review] DOMAIN BRIEF\n       \
                     cleanroom run NAME [BRIEF]\n       \
                     cleanroom run --probe NAME\n       \
                     cleanroom import NAME\n       \
                     cleanroom test\n       \
                     cleanroom names LANE\n       \
                     cleanroom check [ROOT]\n       \
                     cleanroom scan [--lexicon DIR] [--allow FILE] PATH...\n       \
                     cleanroom mirror [--lexicon DIR] SPEC DECODE MODEL...\n       \
                     cleanroom lexicon LOGS_DIR... -- WORDS ROUTES";

const DEFAULT_LEXICON: &str = "tools/cleanroom/scan_lexicon";
const DEFAULT_ALLOW: &str = "tools/cleanroom/scan_allow.txt";

/// All files under `path`, or `path` itself; acquisition errors are never exclusions.
fn files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .is_dir()
    {
        let mut entries = directory_entries(
            fs::read_dir(path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .map(|entry| entry.map(|entry| entry.path())),
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        entries.sort();
        for entry in entries {
            files(&entry, out)?;
        }
    } else {
        out.push(path.to_owned());
    }
    Ok(())
}

fn directory_entries(
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
) -> std::io::Result<Vec<PathBuf>> {
    entries.collect()
}

/// Only directory-discovered non-source binary members are deliberately excluded.
fn source_text(
    path: &Path,
    explicit: bool,
    bytes: std::io::Result<Vec<u8>>,
) -> Result<Option<String>, String> {
    let bytes = bytes.map_err(|e| format!("{}: {e}", path.display()))?;
    match String::from_utf8(bytes) {
        Ok(src) => Ok(Some(src)),
        Err(e)
            if explicit
                || path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    ["rs", "md", "toml"]
                        .iter()
                        .any(|source| e.eq_ignore_ascii_case(source))
                }) =>
        {
            Err(format!("{}: {e}", path.display()))
        }
        Err(_) => Ok(None),
    }
}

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

/// `--flag VALUE` pairs at the front of `args`, then the rest.
type Options<'a> = (Vec<(&'a str, &'a str)>, &'a [String]);

fn options<'a>(args: &'a [String], flags: &[&str]) -> Result<Options<'a>, String> {
    let mut found = Vec::new();
    let mut rest = args;
    while let Some(flag) = rest.first().filter(|flag| flag.starts_with("--")) {
        let [_, value, tail @ ..] = rest else {
            return Err(USAGE.to_owned());
        };
        if !flags.contains(&flag.as_str()) || value.starts_with("--") {
            return Err(USAGE.to_owned());
        }
        found.push((flag.as_str(), value.as_str()));
        rest = tail;
    }
    if rest.iter().any(|arg| arg.starts_with("--")) {
        return Err(USAGE.to_owned());
    }
    Ok((found, rest))
}

fn option<'a>(found: &[(&str, &'a str)], flag: &str, default: &'a str) -> &'a str {
    found
        .iter()
        .find(|(f, _)| *f == flag)
        .map_or(default, |(_, v)| v)
}

fn report(findings: &[Finding], out: &mut String) {
    for f in findings {
        let _ = writeln!(out, "{}:{}: {}: {}", f.path, f.line, f.class, f.detail);
    }
    let counts: Vec<String> = Class::ALL
        .iter()
        .map(|class| {
            format!(
                "{class} {}",
                findings.iter().filter(|f| f.class == *class).count()
            )
        })
        .collect();
    let _ = writeln!(out, "counts: {}", counts.join(", "));
}

fn run_scan(args: &[String]) -> Result<(String, bool), String> {
    let (opts, paths) = options(args, &["--lexicon", "--allow"])?;
    if paths.is_empty() {
        return Err(USAGE.to_owned());
    }
    let lex = Lexicon::load(Path::new(option(&opts, "--lexicon", DEFAULT_LEXICON)))?;
    let allow = Allow::parse(&read(option(&opts, "--allow", DEFAULT_ALLOW))?);
    let mut findings = Vec::new();
    for path in paths {
        if path == "-" {
            scan::file(&lex, &allow, "-", &read("-")?, &mut findings);
            continue;
        }
        let mut list = Vec::new();
        files(Path::new(path), &mut list)?;
        for file in list {
            let Some(src) = source_text(&file, file == Path::new(path), fs::read(&file))? else {
                continue;
            };
            scan::file(
                &lex,
                &allow,
                &file.display().to_string(),
                &src,
                &mut findings,
            );
        }
    }
    let mut out = String::new();
    report(&findings, &mut out);
    Ok((out, !findings.is_empty()))
}

fn run_mirror(args: &[String]) -> Result<(String, bool), String> {
    let (opts, rest) = options(args, &["--lexicon"])?;
    let [spec, decode, model @ ..] = rest else {
        return Err(USAGE.to_owned());
    };
    let lex = Lexicon::load(Path::new(option(&opts, "--lexicon", DEFAULT_LEXICON)))?;
    let decode = if decode == "-" {
        String::new()
    } else {
        read(decode)?
    };
    let mut sources = Vec::new();
    for path in model {
        let mut list = Vec::new();
        files(Path::new(path), &mut list)?;
        for file in list
            .into_iter()
            .filter(|f| f.extension().is_some_and(|e| e == "rs"))
        {
            sources.push((
                file.display().to_string(),
                read(&file.display().to_string())?,
            ));
        }
    }
    let mut failed = false;
    let (findings, summary) =
        mirror::check(&lex, spec, &read(spec)?, &decode, &sources, &mut failed);
    let mut out = String::new();
    report(&findings, &mut out);
    out.push_str(&summary);
    Ok((out, failed))
}

fn sorted(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort_by_key(|path| path.display().to_string());
    paths
}

fn salt() -> Result<String, String> {
    let mut bytes = [0_u8; 8];
    fs::File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .map_err(|e| format!("/dev/urandom: {e}"))?;
    Ok(bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    }))
}

fn run_lexicon(args: &[String]) -> Result<(String, bool), String> {
    let Some(split) = args.iter().position(|arg| arg == "--") else {
        return Err(USAGE.to_owned());
    };
    let (log_dirs, inputs) = args.split_at(split);
    let [_, words, routes] = inputs else {
        return Err(USAGE.to_owned());
    };
    let mut plain = Plain::default();
    for dir in log_dirs {
        let mut found = Vec::new();
        files(Path::new(dir), &mut found)?;
        found.retain(|path| path.extension().is_some_and(|e| e == "txt"));
        for log in sorted(found) {
            plain.bank_log(&read(&log.display().to_string())?);
        }
    }
    let sources = Path::new("crates").join("verify").join("src");
    let mut verify = Vec::new();
    files(&sources, &mut verify)?;
    verify.retain(|path| {
        path.extension().is_some_and(|e| e == "rs")
            && path.file_name().is_some_and(|n| n != "source.rs")
    });
    let rust = std::iter::once(sources.join("source.rs"))
        .chain(sorted(verify))
        .chain(std::iter::once(PathBuf::from("crates/data/src/pose.rs")));
    for file in rust {
        plain.observer_rust(&read(&file.display().to_string())?);
    }
    let mut notes = directory_entries(
        fs::read_dir("docs/behaviours")
            .map_err(|e| format!("docs/behaviours: {e}"))?
            .map(|entry| entry.map(|entry| entry.path())),
    )
    .map_err(|e| format!("docs/behaviours: {e}"))?;
    notes.retain(|path| {
        path.extension().is_some_and(|e| e == "md")
            && path
                .file_stem()
                .and_then(|stem| Path::new(stem).extension())
                .is_some_and(|e| e == "decode")
    });
    for note in sorted(notes) {
        plain.decode_notes(&read(&note.display().to_string())?);
    }
    read(words)?
        .lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim())
        .filter(|w| !w.is_empty())
        .for_each(|w| plain.distinctive(w));
    read(routes)?
        .lines()
        .filter(|l| !l.is_empty())
        .for_each(|marker| plain.route(marker));
    Ok((plain.write(Path::new(DEFAULT_LEXICON), &salt()?)?, false))
}

fn vocabulary(root: &Path) -> Result<(Lexicon, Allow), String> {
    let lex = Lexicon::load(&root.join(DEFAULT_LEXICON))?;
    let allow_path = root.join(DEFAULT_ALLOW);
    let allow = Allow::parse(
        &fs::read_to_string(&allow_path).map_err(|e| format!("{}: {e}", allow_path.display()))?,
    );
    Ok((lex, allow))
}

fn scan_text(repo: &Path, name: &str, text: &str) -> Result<String, String> {
    let (lex, allow) = vocabulary(repo)?;
    let mut findings = Vec::new();
    scan::file(&lex, &allow, name, text, &mut findings);
    let mut out = String::new();
    for f in &findings {
        let _ = writeln!(out, "{}:{}: {}: {}", f.path, f.line, f.class, f.detail);
    }
    Ok(out)
}

/// `[--commit COMMIT] [--review] DOMAIN BRIEF`, as `export` and `launch` take them.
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

fn run_check(args: &[String]) -> Result<(String, bool), String> {
    let root = match args {
        [] => Path::new("."),
        [root] => Path::new(root),
        _ => return Err(USAGE.to_owned()),
    };
    let found = rules::check(root, &rules::Policy::load(Path::new("."))?)?;
    let mut out = String::new();
    for finding in &found {
        let _ = writeln!(out, "{finding}");
    }
    let _ = writeln!(out, "rules: {} findings", found.len());
    Ok((out, !found.is_empty()))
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
        [command, lane] if command == "names" => {
            read("-").and_then(|r| run::names(&r, Path::new("."), Path::new(lane)))
        }
        [command, rest @ ..] if command == "check" => run_check(rest),
        [command, rest @ ..] if command == "scan" => run_scan(rest),
        [command, rest @ ..] if command == "mirror" => run_mirror(rest),
        [command, rest @ ..] if command == "lexicon" => run_lexicon(rest),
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

#[cfg(test)]
mod tests;
