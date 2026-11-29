//! The engine's size: the code lines of each crate that ends up in the app binary, against the
//! ceiling in `volume.toml`. The binary's crates are `crates/app` and every workspace crate it
//! reaches through the `path` entries of normal and build dependencies, target-specific tables
//! included; dev-dependencies don't ship. A code line is one with something besides comments and
//! blanks, in a Rust file under the crate's `src/` that is neither named `tests.rs` or
//! `<name>_tests.rs` nor under a `tests` folder. Inline test modules still count. Every other crate under `crates/` is listed
//! after the total, outside it. With a revision it also counts that revision's tree, read from
//! git, and prints each crate's change. It is a report: it never fails above the ceiling.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::changes;

const APP: &str = "crates/app";
const CLEAN: &str = "crates/clean/";
const CEILING: &str = include_str!("volume.toml");
const DEPENDENCY_TABLES: [&str; 2] = ["dependencies", "build-dependencies"];

/// Where a crate's files are read from: the working tree, or a revision's tree.
trait Source {
    /// The text of the file at `path`, or `None` where there is none.
    fn text(&self, path: &str) -> Result<Option<String>, String>;
    /// Every file under `crates/`, as a path from the repository root.
    fn files(&self) -> Result<Vec<String>, String>;
    /// The Rust files under `directory` with their text.
    fn rust(&self, directory: &str) -> Result<Vec<(String, String)>, String>;
}

struct WorkingTree<'a> {
    root: &'a Path,
}

impl Source for WorkingTree<'_> {
    fn text(&self, path: &str) -> Result<Option<String>, String> {
        match fs::read_to_string(self.root.join(path)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{path}: {error}")),
        }
    }

    fn files(&self) -> Result<Vec<String>, String> {
        let listed = git(
            self.root,
            &[
                "ls-files",
                "-z",
                "-co",
                "--exclude-standard",
                "--",
                "crates",
            ],
        )?;
        Ok(listed
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn rust(&self, directory: &str) -> Result<Vec<(String, String)>, String> {
        let prefix = format!("{directory}/");
        let mut found = Vec::new();
        for path in self.files()? {
            if path.starts_with(&prefix)
                && Path::new(&path)
                    .extension()
                    .is_some_and(|extension| extension == "rs")
                && let Some(text) = self.text(&path)?
            {
                found.push((path, text));
            }
        }
        Ok(found)
    }
}

struct Revision<'a> {
    root: &'a Path,
    commit: String,
}

impl Source for Revision<'_> {
    fn text(&self, path: &str) -> Result<Option<String>, String> {
        changes::file_at(self.root, &self.commit, path)
    }

    fn files(&self) -> Result<Vec<String>, String> {
        let listed = git(
            self.root,
            &[
                "ls-tree",
                "-r",
                "-z",
                "--name-only",
                &self.commit,
                "--",
                "crates",
            ],
        )?;
        Ok(listed
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn rust(&self, directory: &str) -> Result<Vec<(String, String)>, String> {
        changes::files_at(self.root, &self.commit, &[directory])
    }
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["-c", "core.quotePath=off"])
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("git {}: {e}", args.join(" ")))
}

/// The crates the app binary is built from: `crates/app` and every crate its manifests reach
/// through `path` dependencies, as directories from the repository root.
fn binary_crates(
    manifest: &dyn Fn(&str) -> Result<Option<String>, String>,
) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let mut queue = VecDeque::from([APP.to_owned()]);
    while let Some(directory) = queue.pop_front() {
        if !found.insert(directory.clone()) {
            continue;
        }
        let path = format!("{directory}/Cargo.toml");
        let text = manifest(&path)?.ok_or_else(|| format!("{path}: no manifest"))?;
        let table: toml::Table = toml::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        for dependency in path_dependencies(&table) {
            queue.push_back(joined(&directory, &dependency));
        }
    }
    Ok(found)
}

/// The `path` of every normal and build dependency a manifest names, target tables included.
fn path_dependencies(manifest: &toml::Table) -> Vec<String> {
    let targets = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|targets| targets.values().filter_map(toml::Value::as_table));
    std::iter::once(manifest)
        .chain(targets)
        .flat_map(|table| {
            DEPENDENCY_TABLES
                .iter()
                .filter_map(|name| table.get(*name).and_then(toml::Value::as_table))
        })
        .flat_map(toml::Table::values)
        .filter_map(|dependency| dependency.get("path").and_then(toml::Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// `relative` taken from `directory`, with `.` and `..` resolved by name.
fn joined(directory: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = directory.split('/').filter(|p| !p.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                let _ = parts.pop();
            }
            name => parts.push(name),
        }
    }
    parts.join("/")
}

/// Every crate under `crates/`: each folder holding a `Cargo.toml` there or under `crates/clean/`.
fn all_crates(files: &[String]) -> BTreeSet<String> {
    files
        .iter()
        .filter_map(|path| path.strip_suffix("/Cargo.toml"))
        .filter(|directory| {
            let depth = directory.matches('/').count();
            depth == 1 || (directory.starts_with(CLEAN) && depth == 2)
        })
        .map(str::to_owned)
        .collect()
}

/// Whether a file under a crate's `src/` counts: not test code by its name or folder.
fn counted(path: &str, directory: &str) -> bool {
    let Some(inside) = path.strip_prefix(&format!("{directory}/src/")) else {
        return false;
    };
    let mut parts = inside.split('/').peekable();
    while let Some(part) = parts.next() {
        let last = parts.peek().is_none();
        if (!last && part == "tests") || (last && is_test_name(part)) {
            return false;
        }
    }
    true
}

/// Whether a file name is a test module's: `tests.rs` or `<name>_tests.rs`.
fn is_test_name(name: &str) -> bool {
    name == "tests.rs" || name.ends_with("_tests.rs")
}

/// What a line scan is inside when the line ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Within {
    #[default]
    Code,
    /// Block comments, with their nesting depth.
    Comment(usize),
    /// A string literal; raw strings carry the number of `#`s that close them.
    Text { raw: Option<usize> },
}

/// The code lines of a Rust file: lines holding anything besides comments and whitespace.
fn code_lines(text: &str) -> usize {
    let mut within = Within::Code;
    let mut count = 0_usize;
    for line in text.lines() {
        let (code, after) = scan(line, within);
        within = after;
        if code {
            count = count.saturating_add(1);
        }
    }
    count
}

/// Whether `line` holds code, and what the scan is inside at its end.
fn scan(line: &str, start: Within) -> (bool, Within) {
    let chars: Vec<char> = line.chars().collect();
    let mut within = start;
    let mut code = matches!(start, Within::Text { .. });
    let mut at = 0_usize;
    while let Some(&here) = chars.get(at) {
        let next = chars.get(at.saturating_add(1)).copied();
        let step = match within {
            Within::Comment(depth) => match (here, next) {
                ('*', Some('/')) => {
                    within = depth
                        .checked_sub(1)
                        .filter(|d| *d > 0)
                        .map_or(Within::Code, Within::Comment);
                    2
                }
                ('/', Some('*')) => {
                    within = Within::Comment(depth.saturating_add(1));
                    2
                }
                _ => 1,
            },
            Within::Text { raw: None } => match here {
                '\\' => 2,
                '"' => {
                    within = Within::Code;
                    1
                }
                _ => 1,
            },
            Within::Text { raw: Some(hashes) } => {
                if here == '"' && closes(&chars, at.saturating_add(1), hashes) {
                    within = Within::Code;
                    hashes.saturating_add(1)
                } else {
                    1
                }
            }
            Within::Code => match (here, next) {
                ('/', Some('/')) => break,
                ('/', Some('*')) => {
                    within = Within::Comment(1);
                    2
                }
                _ if here.is_whitespace() => 1,
                _ => {
                    code = true;
                    let (step, entered) = code_step(&chars, at);
                    within = entered;
                    step
                }
            },
        };
        at = at.saturating_add(step);
    }
    (code, within)
}

/// Whether `hashes` `#`s follow at `from`, closing a raw string.
fn closes(chars: &[char], from: usize, hashes: usize) -> bool {
    (0..hashes).all(|offset| chars.get(from.saturating_add(offset)) == Some(&'#'))
}

/// How far one step of code reaches from `at`, and whether it opens a string.
fn code_step(chars: &[char], at: usize) -> (usize, Within) {
    let here = chars.get(at).copied();
    let after = |offset: usize| chars.get(at.saturating_add(offset)).copied();
    match here {
        Some('"') => (1, Within::Text { raw: None }),
        Some('r') if !word_before(chars, at) => {
            let hashes = (1..chars.len())
                .take_while(|offset| after(*offset) == Some('#'))
                .count();
            if after(hashes.saturating_add(1)) == Some('"') {
                (hashes.saturating_add(2), Within::Text { raw: Some(hashes) })
            } else {
                (1, Within::Code)
            }
        }
        Some('\'') => match (after(1), after(2)) {
            (Some('\\'), _) => {
                let close = (2..chars.len())
                    .take_while(|offset| after(*offset).is_some_and(|c| c != '\''))
                    .count();
                (close.saturating_add(3), Within::Code)
            }
            (Some(_), Some('\'')) => (3, Within::Code),
            _ => (1, Within::Code),
        },
        _ => (1, Within::Code),
    }
}

/// Whether a word character sits just before `at`, so an `r` there is part of a name.
fn word_before(chars: &[char], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|before| chars.get(before))
        .is_some_and(|c| c.is_alphanumeric() || *c == '_')
}

/// The code lines of each crate a source holds, the binary's crates first.
struct Counted {
    binary: BTreeMap<String, usize>,
    outside: BTreeMap<String, usize>,
}

fn count(source: &dyn Source) -> Result<Counted, String> {
    let binary_set = binary_crates(&|path| source.text(path))?;
    let mut binary = BTreeMap::new();
    let mut outside = BTreeMap::new();
    for directory in all_crates(&source.files()?) {
        let lines = source
            .rust(&format!("{directory}/src"))?
            .iter()
            .filter(|(path, _)| counted(path, &directory))
            .map(|(_, text)| code_lines(text))
            .fold(0_usize, usize::saturating_add);
        if binary_set.contains(&directory) {
            binary.insert(directory, lines);
        } else {
            outside.insert(directory, lines);
        }
    }
    Ok(Counted { binary, outside })
}

fn ceiling() -> Result<usize, String> {
    let table: toml::Table = toml::from_str(CEILING).map_err(|e| format!("volume.toml: {e}"))?;
    table
        .get("ceiling")
        .and_then(toml::Value::as_integer)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| "volume.toml: no ceiling".to_owned())
}

fn total(counts: &BTreeMap<String, usize>) -> usize {
    counts.values().copied().fold(0, usize::saturating_add)
}

fn clean(counts: &BTreeMap<String, usize>) -> (usize, usize) {
    counts
        .iter()
        .filter(|(directory, _)| directory.starts_with(CLEAN))
        .fold((0, 0), |(crates, lines), (_, count)| {
            (crates.saturating_add(1), lines.saturating_add(*count))
        })
}

fn signed(after: usize, before: usize) -> String {
    if after >= before {
        format!("+{}", after.saturating_sub(before))
    } else {
        format!("-{}", before.saturating_sub(after))
    }
}

fn against(total: usize, ceiling: usize) -> String {
    if total > ceiling {
        format!("{total} of {ceiling} ({} over)", signed(total, ceiling))
    } else {
        format!(
            "{total} of {ceiling} ({} under)",
            ceiling.saturating_sub(total)
        )
    }
}

/// The report for the working tree alone.
fn report(now: &Counted, ceiling: usize) -> String {
    let mut out = String::from("in the binary                         lines\n");
    for (directory, lines) in &now.binary {
        let _ = writeln!(out, "{directory:<36}{lines:>7}");
    }
    let (crates, lines) = clean(&now.binary);
    let _ = writeln!(
        out,
        "{:<36}{lines:>7}",
        format!("crates/clean ({crates} crates)")
    );
    let _ = writeln!(out, "engine total {}", against(total(&now.binary), ceiling));
    let _ = writeln!(out, "\noutside the binary                    lines");
    for (directory, lines) in &now.outside {
        let _ = writeln!(out, "{directory:<36}{lines:>7}");
    }
    out
}

/// The report of a revision's counts beside the working tree's.
fn compared(before: &Counted, now: &Counted, revision: &str, ceiling: usize) -> String {
    let mut out = format!(
        "in the binary                        {:>9}{:>9}{:>9}\n",
        short(revision),
        "now",
        "change"
    );
    let rows =
        |earlier: &BTreeMap<String, usize>, later: &BTreeMap<String, usize>, out: &mut String| {
            let names: BTreeSet<&String> = earlier.keys().chain(later.keys()).collect();
            for directory in names {
                let was = earlier.get(directory).copied().unwrap_or(0);
                let is = later.get(directory).copied().unwrap_or(0);
                let _ = writeln!(out, "{directory:<37}{was:>9}{is:>9}{:>9}", signed(is, was));
            }
        };
    rows(&before.binary, &now.binary, &mut out);
    let (_, was) = clean(&before.binary);
    let (crates, is) = clean(&now.binary);
    let _ = writeln!(
        out,
        "{:<37}{was:>9}{is:>9}{:>9}",
        format!("crates/clean ({crates} crates)"),
        signed(is, was)
    );
    let (was, is) = (total(&before.binary), total(&now.binary));
    let _ = writeln!(
        out,
        "engine total {}, {} since {}",
        against(is, ceiling),
        signed(is, was),
        short(revision)
    );
    let _ = writeln!(
        out,
        "\noutside the binary                   {:>9}{:>9}{:>9}",
        short(revision),
        "now",
        "change"
    );
    rows(&before.outside, &now.outside, &mut out);
    out
}

fn short(revision: &str) -> String {
    revision.chars().take(9).collect()
}

/// The report: the working tree's counts, beside `revision`'s when one is named.
pub fn run(root: &Path, revision: Option<&str>) -> Result<String, String> {
    let ceiling = ceiling()?;
    let now = count(&WorkingTree { root })?;
    let Some(revision) = revision else {
        return Ok(report(&now, ceiling));
    };
    let commit = git(
        root,
        &["rev-parse", "--verify", &format!("{revision}^{{commit}}")],
    )?
    .trim()
    .to_owned();
    let before = count(&Revision { root, commit })?;
    Ok(compared(&before, &now, revision, ceiling))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_lines_and_comments_are_not_code() {
        let text = "// a comment\n\n    /// a doc\n//! inner\nfn a() {}\n    \n";
        assert_eq!(code_lines(text), 1);
    }

    #[test]
    fn a_block_comment_spanning_lines_is_not_code() {
        let text = "/* opens\n still inside /* nested */\n closes */\nfn a() {}\n";
        assert_eq!(code_lines(text), 1);
    }

    #[test]
    fn code_after_a_closing_block_comment_counts() {
        assert_eq!(code_lines("/* note */ fn a() {}\n/* only */\n"), 1);
    }

    #[test]
    fn comment_markers_inside_strings_are_code() {
        let text = "let a = \"//\";\nlet b = \"/*\";\nfn c() {}\nlet d = r#\"/* \"# ;\n";
        assert_eq!(code_lines(text), 4);
    }

    #[test]
    fn a_string_spanning_lines_counts_every_line() {
        let text = "let a = \"first\n// still the string\n\";\n";
        assert_eq!(code_lines(text), 3);
    }

    #[test]
    fn a_char_literal_quote_opens_no_string() {
        assert_eq!(code_lines("let q = '\"';\n// comment\nlet e = '\\'';\n"), 2);
    }

    #[test]
    fn test_files_and_folders_are_not_counted() {
        let crate_dir = "crates/game";
        assert!(counted("crates/game/src/lib.rs", crate_dir));
        assert!(counted("crates/game/src/production/played.rs", crate_dir));
        assert!(!counted("crates/game/src/production/tests.rs", crate_dir));
        assert!(!counted(
            "crates/game/src/production/tests/weapons.rs",
            crate_dir
        ));
        assert!(!counted("crates/game/tests/replay.rs", crate_dir));
        assert!(!counted(
            "crates/game/src/played/getaway_tests.rs",
            crate_dir
        ));
        assert!(counted("crates/game/src/latests.rs", crate_dir));
    }

    #[test]
    fn an_inline_test_module_counts() {
        assert_eq!(code_lines("fn a() {}\n#[cfg(test)]\nmod tests {\n}\n"), 4);
    }

    fn manifests(path: &str) -> Option<String> {
        let text = match path {
            "crates/app/Cargo.toml" => {
                "[dependencies]\ngame = { path = \"../game\" }\nserde = \"1\"\n\
                 [dev-dependencies]\nverify = { path = \"../verify\" }\n"
            }
            "crates/game/Cargo.toml" => {
                "[dependencies]\nmodel = { path = \"../clean/model\" }\n\
                 [build-dependencies]\nbuilder = { path = \"../builder\" }\n\
                 [target.'cfg(unix)'.dependencies]\nunix = { path = \"./../unix\" }\n"
            }
            "crates/clean/model/Cargo.toml" => {
                "[dependencies]\nderive = { path = \"../../derive\" }\n\
                 game = { path = \"../../game\" }\n"
            }
            "crates/builder/Cargo.toml" | "crates/unix/Cargo.toml" | "crates/derive/Cargo.toml" => {
                "[package]\nname = \"x\"\n"
            }
            _ => return None,
        };
        Some(text.to_owned())
    }

    #[test]
    fn the_binary_takes_normal_build_target_and_proc_macro_crates_but_no_dev_ones() {
        let found = binary_crates(&|path| Ok(manifests(path))).unwrap();
        let names: Vec<&str> = found.iter().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "crates/app",
                "crates/builder",
                "crates/clean/model",
                "crates/derive",
                "crates/game",
                "crates/unix",
            ]
        );
    }

    #[test]
    fn a_dependency_without_a_manifest_is_an_error() {
        let missing = |path: &str| {
            Ok((path == "crates/app/Cargo.toml")
                .then(|| "[dependencies]\ngone = { path = \"../gone\" }\n".to_owned()))
        };
        assert!(binary_crates(&missing).is_err());
    }

    #[test]
    fn this_repositorys_binary_reaches_the_engine_and_not_the_verifier() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let found = binary_crates(&|path| WorkingTree { root: &root }.text(path)).unwrap();
        for engine in [
            "crates/app",
            "crates/game",
            "crates/data",
            "crates/clean/types",
        ] {
            assert!(found.contains(engine), "{engine} is not in {found:?}");
        }
        for outside in ["crates/verify", "crates/tools", "crates/oracle"] {
            assert!(!found.contains(outside), "{outside} is in {found:?}");
        }
    }

    #[test]
    fn crates_are_the_folders_with_a_manifest_at_their_depth() {
        let files = [
            "crates/game/Cargo.toml",
            "crates/clean/types/Cargo.toml",
            "crates/clean/Cargo.toml",
            "crates/game/fixtures/inner/Cargo.toml",
            "crates/README.md",
        ]
        .map(str::to_owned);
        let names: Vec<String> = all_crates(&files).into_iter().collect();
        assert_eq!(names, ["crates/clean", "crates/clean/types", "crates/game"]);
    }

    #[test]
    fn a_change_is_signed_and_the_total_names_how_far_over_it_is() {
        assert_eq!(signed(5, 7), "-2");
        assert_eq!(signed(7, 5), "+2");
        assert_eq!(against(61_000, 60_000), "61000 of 60000 (+1000 over)");
        assert_eq!(against(59_000, 60_000), "59000 of 60000 (1000 under)");
    }
}
