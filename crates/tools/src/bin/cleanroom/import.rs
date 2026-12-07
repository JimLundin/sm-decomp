use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::process::{Lane, git, host_git, inode, output, repo};
use crate::rules::Edge;
use crate::run::{self, Sandbox};
use crate::{export, refusal, rules, scan, vocabulary};

const CAPABILITY: &[&str] = &[
    "-A",
    "warnings",
    "-A",
    "clippy::all",
    "-A",
    "clippy::pedantic",
    "-A",
    "clippy::nursery",
    "-A",
    "clippy::restriction",
];

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Mirror(PathBuf);

const GIT_ENTRIES: &[&str] = &[
    "objects",
    "refs",
    "HEAD",
    "index",
    "logs",
    "COMMIT_EDITMSG",
    "ORIG_HEAD",
    "config",
    "info",
    "hooks",
];
pub const GIT_READ_ONLY: &[&str] = &["config", "info", "hooks"];
const MIRROR_MAX_MB: u64 = 1024;

pub fn git_breaches(lane: &Lane) -> Result<Vec<String>, String> {
    let src = lane.export.join(".git");
    let meta = fs::symlink_metadata(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    if !meta.is_dir() {
        return Ok(vec![format!("{} is not a directory", src.display())]);
    }
    let read = |path: &Path| fs::read(path).map_err(|e| format!("{}: {e}", path.display()));
    if read(&lane.git_inode())? != inode(&meta).into_bytes() {
        return Ok(vec![format!(
            "{} is not the folder `cleanroom export` made",
            src.display()
        )]);
    }
    let mut found = Vec::new();
    if fs::read(src.join("config")).ok() != Some(read(&lane.git_config())?) {
        found.push(format!(
            "{} is not the exported configuration",
            src.join("config").display()
        ));
    }
    for folder in ["info", "hooks"] {
        let dir = src.join(folder);
        let empty = fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir())
            && fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_none());
        if !empty {
            found.push(format!(
                "{} is not the empty exported folder",
                dir.display()
            ));
        }
    }
    for entry in fs::read_dir(&src).map_err(|e| format!("{}: {e}", src.display()))? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        if !GIT_ENTRIES.iter().any(|e| name == *e) {
            found.push(format!("{} is not git's", src.join(name).display()));
        }
    }
    let mut stack = vec![src.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            let path = entry.path();
            if kind.is_dir() {
                stack.push(path);
            } else if !kind.is_file() {
                found.push(format!("{} is not a file or folder", path.display()));
            }
        }
    }
    for pointer in ["objects/info/alternates", "objects/info/http-alternates"] {
        if fs::symlink_metadata(src.join(pointer)).is_ok() {
            found.push(format!(
                "{} points git elsewhere",
                src.join(pointer).display()
            ));
        }
    }
    let mut stack = vec![lane.export.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path == src {
                continue;
            }
            if entry.file_name() == ".git" {
                found.push(format!(
                    "{} is a .git other than the export's",
                    path.display()
                ));
            } else if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                stack.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn size(dir: &Path) -> Result<u64, String> {
    let mut total = 0u64;
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        total = total.saturating_add(if meta.is_dir() {
            size(&entry.path())?
        } else {
            meta.len()
        });
    }
    Ok(total)
}

impl Mirror {
    fn of(lane: &Lane, at: &Path, max_mb: u64) -> Result<Self, String> {
        let src = lane.export.join(".git");
        let breaches = git_breaches(lane)?;
        if !breaches.is_empty() {
            return Err(format!(
                "the export's .git holds what no session's git leaves:\n{}",
                breaches.join("\n")
            ));
        }
        let bytes = size(&src.join("objects"))?;
        if bytes > max_mb.saturating_mul(1 << 20) {
            return Err(format!(
                "{} holds {bytes} bytes, over CLEANROOM_MIRROR_MAX_MB={max_mb}",
                src.join("objects").display()
            ));
        }
        output(
            git(Path::new("."))
                .args(["init", "-q", "--bare", "--template="])
                .arg(at),
        )?;
        copy_files(&src.join("objects"), &at.join("objects"))?;
        let head = main_ref(&src)?;
        let mirror = Self(at.to_owned());
        output(mirror.git().args(["update-ref", "refs/heads/main", &head]))?;
        output(
            mirror
                .git()
                .args(["symbolic-ref", "HEAD", "refs/heads/main"]),
        )?;
        Ok(mirror)
    }

    fn git(&self) -> Command {
        git(&self.0)
    }

    fn text(&self, args: &[&str]) -> Result<String, String> {
        output(self.git().args(args))
    }

    fn blob(&self, object: &str) -> Result<Vec<u8>, String> {
        let out = self
            .git()
            .args(["cat-file", "blob", object])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(format!("can't read {object}"))
        }
    }

    fn show(&self, rev: &str, path: &str) -> Option<String> {
        String::from_utf8(self.blob(&format!("{rev}:{path}")).ok()?).ok()
    }

    fn lines(&self, args: &[&str]) -> Result<Vec<String>, String> {
        Ok(self.text(args)?.lines().map(str::to_owned).collect())
    }
}

pub fn copy_files(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_files(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        } else {
            return Err(format!(
                "{} is not a file or folder",
                entry.path().display()
            ));
        }
    }
    Ok(())
}

fn main_ref(git_dir: &Path) -> Result<String, String> {
    fs::read_to_string(git_dir.join("refs/heads/main"))
        .map(|text| text.trim().to_owned())
        .map_err(|_| format!("{} has no main branch", git_dir.display()))
}

fn unpack(mirror: &Mirror, rev: &str, paths: &[&str], dest: &Path) -> Result<(), String> {
    let listing = mirror.text(&[&["ls-tree", "-r", "-z", rev, "--"][..], paths].concat())?;
    for entry in listing.split('\0').filter(|e| !e.is_empty()) {
        let (meta, path) = entry.split_once('\t').unwrap_or((entry, ""));
        let [mode, _, object] = meta.split(' ').collect::<Vec<_>>()[..] else {
            return Err(format!("can't read the tree entry {entry}"));
        };
        let plain = Path::new(path)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !matches!(mode, "100644" | "100755") || !plain {
            return Err(format!("{path} in {rev} is not a plain file"));
        }
        let target = dest.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&target, mirror.blob(object)?).map_err(|e| e.to_string())?;
    }
    Ok(())
}

const OWNERS: &str = "tools/cleanroom/adjusted_rule_owners";
const DENY: &str = rules::DENY;
const LOCK: &str = "Cargo.lock";

fn wrappers(line: &str) -> Option<(&str, Vec<&str>, &str)> {
    let open = line
        .find("wrappers = [")?
        .saturating_add("wrappers = [".len());
    let (head, rest) = line.split_at(open);
    let (list, tail) = rest.split_at(rest.find(']')?);
    let names = list
        .split(',')
        .map(|n| n.trim().trim_matches('"'))
        .filter(|n| !n.is_empty())
        .collect();
    Some((head, names, tail))
}

const READ_BY_CLEAN_CRATES: &str = "MODEL decision 43: clean crates read the model's types";

/// An area crate's row the import extends says why a clean crate may now depend on it.
fn read_by_clean_crates(tail: &str) -> String {
    if tail.contains(READ_BY_CLEAN_CRATES) {
        return tail.to_owned();
    }
    let Some((before, reason)) = tail.split_once("reason = \"") else {
        return tail.replacen(
            " }",
            &format!(", reason = \"{READ_BY_CLEAN_CRATES}\" }}"),
            1,
        );
    };
    format!("{before}reason = \"{READ_BY_CLEAN_CRATES}; {reason}")
}

fn add_wrappers(text: &str, edges: &BTreeSet<Edge>) -> Result<String, String> {
    let missing = rules::missing_rows(text, edges)?;
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let at = line.trim_start();
        let added: Vec<&str> = missing
            .iter()
            .filter(|edge| at.starts_with(&format!("{{ crate = \"{}\", wrappers = [", edge.target)))
            .map(|edge| edge.dependent.as_str())
            .collect();
        if added.is_empty() {
            lines.push(line.to_owned());
            continue;
        }
        let (head, mut names, tail) =
            wrappers(line).ok_or_else(|| format!("{DENY}: unreadable row: {line}"))?;
        names.extend(added);
        let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
        let shared = ["types", "vector_file"]
            .iter()
            .any(|krate| at.starts_with(&format!("{{ crate = \"{krate}\",")));
        let tail = if shared {
            tail.to_owned()
        } else {
            read_by_clean_crates(tail)
        };
        lines.push(format!("{head}{}{tail}", quoted.join(", ")));
    }
    let edited = lines.join("\n") + "\n";
    let left = rules::missing_rows(&edited, edges)?;
    if let Some(edge) = left.first() {
        return Err(format!(
            "{edge}, and its row is not one line the import can extend"
        ));
    }
    Ok(edited)
}

fn parameter_entries(spec: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut entry = None;
    for line in spec.lines() {
        if let Some(heading) = line.strip_prefix("### ") {
            entry = heading.split_whitespace().next();
        } else if let Some(name) = entry
            && line
                .strip_prefix("- switch:")
                .map(|rest| rest.trim_start().trim_start_matches('*'))
                .is_some_and(|rest| {
                    rest.get(..9)
                        .is_some_and(|w| w.eq_ignore_ascii_case("parameter"))
                })
        {
            found.push(name);
            entry = None;
        }
    }
    found
}

fn refused(path: &str, crates: &[String]) -> Option<&'static str> {
    let Some(inside) = path
        .strip_prefix(export::CLEAN)
        .and_then(|p| p.strip_prefix('/'))
    else {
        return Some("is outside the clean crates");
    };
    let Some((krate, rest)) = inside.split_once('/') else {
        return Some("is not in a clean crate");
    };
    if !crates.iter().any(|c| c == krate) {
        return Some("is in no existing clean crate: a round adds no crate");
    }
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.contains(&".gitattributes") {
        return Some("is an attributes file");
    }
    if parts.contains(&".cargo") {
        return Some("is cargo configuration");
    }
    if parts.iter().any(|p| p.starts_with('.') || p.is_empty()) {
        return Some("is hidden");
    }
    if parts.last() == Some(&"build.rs") {
        return Some("is a build script");
    }
    match parts.as_slice() {
        ["Cargo.toml"] => None,
        ["src" | "tests", .., file] if Path::new(file).extension().is_some_and(|e| e == "rs") => {
            None
        }
        _ => Some("is not the manifest or a Rust source under src/ or tests/"),
    }
}

struct Import {
    repo: PathBuf,
    domain: String,
    crates: Vec<String>,
    mirror: Mirror,
    root: String,
}

pub fn run(name: &str) -> Result<(String, bool), String> {
    let repo = repo()?;
    let lane = Lane::of(name)?;
    run_at(&repo, &lane, name).map_err(|refusal| with_brief(&repo, &lane, name, refusal))
}

fn with_brief(repo: &Path, lane: &Lane, name: &str, refusal: String) -> String {
    if !refusal.ends_with(refusal::REFUSED) {
        return refusal;
    }
    let exported = fs::read_to_string(lane.export_root()).unwrap_or_default();
    let head = output(host_git(repo).args(["rev-parse", "--short", "HEAD"])).unwrap_or_default();
    let text = refusal::brief(name, exported.trim(), head.trim(), &refusal);
    let path = lane.dir.join(refusal::BRIEF);
    match fs::write(&path, text) {
        Ok(()) => format!("{refusal}\nrefusal brief: {}", path.display()),
        Err(error) => format!("{refusal}\nno refusal brief: {}: {error}", path.display()),
    }
}

fn run_at(repo: &Path, lane: &Lane, name: &str) -> Result<(String, bool), String> {
    let branch = output(host_git(repo).args(["branch", "--show-current"]))?;
    let dirty = output(host_git(repo).args(["status", "--porcelain", "--untracked-files=no"]))?;
    if branch.trim().is_empty() || !dirty.trim().is_empty() {
        return Err("check out the lane branch, with nothing uncommitted, first".to_owned());
    }
    let scratch = Scratch(lane.dir.join("import"));
    let _ = fs::remove_dir_all(&scratch.0);
    fs::create_dir_all(&scratch.0).map_err(|e| e.to_string())?;
    let max_mb = match std::env::var("CLEANROOM_MIRROR_MAX_MB") {
        Ok(mb) => mb
            .parse()
            .map_err(|e| format!("CLEANROOM_MIRROR_MAX_MB={mb}: {e}"))?,
        Err(_) => MIRROR_MAX_MB,
    };
    let mirror = Mirror::of(lane, &scratch.0.join("export.git"), max_mb)?;
    let roots = mirror.lines(&["rev-list", "--max-parents=0", "main"])?;
    let exported = fs::read_to_string(lane.export_root())
        .map_err(|e| format!("{}: {e}", lane.export_root().display()))?;
    if roots.as_slice() != [exported.trim()] {
        return Err(format!(
            "the export's history doesn't start at its export commit {}",
            exported.trim()
        ));
    }
    let plan = rules::PLAN;
    let area = rules::area_crate(
        &fs::read_to_string(repo.join(plan)).map_err(|e| format!("{plan}: {e}"))?,
        name,
    )?;
    let crates = export::clean_crates(repo)?;
    if area == "types" || !crates.contains(&area) {
        return Err(format!(
            "{plan} houses {name} in {area}, which is not an area crate on this branch"
        ));
    }
    let import = Import {
        domain: name.to_owned(),
        crates,
        root: exported.trim().to_owned(),
        repo: repo.to_owned(),
        mirror,
    };
    let mut out = String::new();
    let commits = import.commits(&mut out)?;
    import.rules(&scratch.0.join("head"), &mut out)?;
    import.names(&mut out)?;
    import.apply(&scratch.0, commits, &mut out)
}

fn refuse(out: &str, why: &str) -> Result<(), String> {
    Err(format!("{out}{why}{}", refusal::REFUSED))
}

impl Import {
    fn commits(&self, out: &mut String) -> Result<usize, String> {
        if !self
            .mirror
            .text(&["rev-list", "--merges", "main"])?
            .trim()
            .is_empty()
        {
            return Err("the export holds a merge commit".to_owned());
        }
        let commits =
            self.mirror
                .lines(&["rev-list", "--reverse", &format!("{}..main", self.root)])?;
        if commits.is_empty() {
            return Err("no commits after the export's".to_owned());
        }
        let mut refused_any = false;
        for c in &commits {
            let subject = self.mirror.text(&["log", "-1", "--format=%s", c])?;
            let short = c.get(..9).unwrap_or(c);
            for line in self.mirror.lines(&[
                "diff-tree",
                "-r",
                "--no-commit-id",
                "--no-renames",
                "--raw",
                c,
            ])? {
                let (meta, path) = line.split_once('\t').unwrap_or((&line, ""));
                let mode = meta.split_whitespace().nth(1).unwrap_or_default();
                if let Some(why) = refused(path, &self.crates) {
                    let _ = writeln!(out, "refused {short} {}: {path} {why}", subject.trim());
                    refused_any = true;
                }
                if matches!(mode, "120000" | "160000") {
                    let _ = writeln!(
                        out,
                        "refused {short} {}: {path} is a symlink or submodule",
                        subject.trim()
                    );
                    refused_any = true;
                }
            }
            let role =
                self.mirror
                    .text(&["log", "-1", "--format=%(trailers:key=Role,valueonly)", c])?;
            if role.trim() != "implementer" {
                let _ = writeln!(
                    out,
                    "refused {short} {}: no 'Role: implementer' trailer",
                    subject.trim()
                );
                refused_any = true;
            }
        }
        if refused_any {
            refuse(out, "a commit reaches outside the clean crates")?;
        }
        Ok(commits.len())
    }

    fn rules(&self, head: &Path, out: &mut String) -> Result<(), String> {
        unpack(&self.mirror, "main", &["crates"], head)?;
        fs::copy(self.repo.join("Cargo.toml"), head.join("Cargo.toml"))
            .map_err(|e| e.to_string())?;
        let found = rules::check(head, &rules::Policy::load(&self.repo)?)?;
        for finding in &found {
            let _ = writeln!(out, "{finding}");
        }
        if !found.is_empty() {
            refuse(
                out,
                &format!("the code rules refuse {} things", found.len()),
            )?;
        }
        out.push_str("import: the code rules pass\n");
        Ok(())
    }

    fn names(&self, out: &mut String) -> Result<(), String> {
        let lex = vocabulary(&self.repo)?;
        let changed = self.mirror.lines(&[
            "diff",
            "--name-only",
            "--no-renames",
            "--diff-filter=d",
            &self.root,
            "main",
            "--",
            "crates/clean",
        ])?;
        let mut added = 0usize;
        for path in &changed {
            let head = self.mirror.show("main", path).unwrap_or_default();
            let start = self.mirror.show(&self.root, path);
            for f in scan::added(&lex, path, start.as_deref(), &head) {
                let _ = writeln!(
                    out,
                    "scan: {}:{}: {}: {}",
                    f.path, f.line, f.class, f.detail
                );
                added = added.saturating_add(1);
            }
        }
        if added > 0 {
            refuse(
                out,
                &format!("the clean-room scan finds {added} hits the export's start doesn't hold"),
            )?;
        }
        let _ = writeln!(
            out,
            "import: the clean-room scan finds nothing new in {} changed files",
            changed.len()
        );
        Ok(())
    }

    fn repo_git(&self) -> Command {
        host_git(&self.repo)
    }

    fn head(&self) -> Result<String, String> {
        Ok(output(self.repo_git().args(["rev-parse", "HEAD"]))?
            .trim()
            .to_owned())
    }

    fn apply(
        &self,
        scratch: &Path,
        commits: usize,
        out: &mut String,
    ) -> Result<(String, bool), String> {
        let before = self.head()?;
        self.owners(out)?;
        let patches = self
            .mirror
            .git()
            .args(["format-patch", "--no-textconv", "--no-ext-diff", "--stdout"])
            .arg(format!("{}..main", self.root))
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let stdout = patches.stdout.ok_or("git format-patch gave no output")?;
        let applied = self
            .repo_git()
            .args(["am", "-q", "--3way"])
            .arg(format!("--include={}/*", export::CLEAN))
            .stdin(stdout)
            .status()
            .map_err(|e| e.to_string())?
            .success();
        if !applied {
            let _ = self.repo_git().args(["am", "--abort"]).status();
            return Err(format!(
                "{out}a patch didn't apply; the branch is at {before}"
            ));
        }
        self.applied(&before, out)?;
        if let Err(error) = self.follow_manifests(out) {
            output(self.repo_git().args(["reset", "-q", "--hard", &before]))?;
            return Err(format!("{out}{error}; nothing applied"));
        }
        self.clippy(scratch, &before, commits, out)
    }

    fn follow_manifests(&self, out: &mut String) -> Result<(), String> {
        output(Command::new("cargo").current_dir(&self.repo).args([
            "metadata",
            "-q",
            "--offline",
            "--format-version",
            "1",
        ]))?;
        let edges = rules::dependencies(&self.repo)?;
        let text = fs::read_to_string(self.repo.join(DENY)).map_err(|e| format!("{DENY}: {e}"))?;
        let missing = rules::missing_rows(&text, &edges)?;
        if !missing.is_empty() {
            fs::write(self.repo.join(DENY), add_wrappers(&text, &edges)?)
                .map_err(|e| format!("{DENY}: {e}"))?;
        }
        let followed = [DENY, LOCK];
        let changed = output(
            self.repo_git()
                .args(["status", "--porcelain", "--"])
                .args(followed),
        )?;
        if changed.trim().is_empty() {
            return Ok(());
        }
        output(self.repo_git().arg("add").arg("--").args(followed))?;
        output(self.repo_git().args([
            "commit",
            "-q",
            "-m",
            &format!(
                "Clean room: {DENY} and {LOCK} follow the manifests of {}'s round [exact]",
                self.domain
            ),
        ]))?;
        for edge in &missing {
            let _ = writeln!(
                out,
                "import: {DENY}'s \"{}\" row now lists \"{}\"; add `{}` to the \"{}\" row of \
                 crates/README.md's crate table",
                edge.target, edge.dependent, edge.target, edge.dependent
            );
        }
        let _ = writeln!(
            out,
            "import: {DENY} and {LOCK} committed as the manifests need"
        );
        Ok(())
    }

    fn owners(&self, out: &mut String) -> Result<(), String> {
        let path = format!("{OWNERS}/{}.toml", self.domain);
        let spec = format!("docs/behaviours/{}.md", self.domain);
        let text = fs::read_to_string(self.repo.join(&spec)).map_err(|e| format!("{spec}: {e}"))?;
        let entries = parameter_entries(&text);
        if !entries.is_empty() && !self.repo.join(&path).exists() {
            let _ = writeln!(
                out,
                "import: add {path}, an owner for each rule of the Parameter entries {}",
                entries.join(", ")
            );
        }
        Ok(())
    }

    fn applied(&self, before: &str, out: &mut String) -> Result<(), String> {
        let outside: Vec<String> =
            output(
                self.repo_git()
                    .args(["diff", "--name-only", before, "HEAD"]),
            )?
            .lines()
            .filter(|p| refused(p, &self.crates).is_some())
            .map(str::to_owned)
            .collect();
        let found = rules::check(&self.repo, &rules::Policy::load(&self.repo)?)?;
        if outside.is_empty() && found.is_empty() {
            return Ok(());
        }
        output(self.repo_git().args(["reset", "-q", "--hard", before]))?;
        for finding in &found {
            let _ = writeln!(out, "{finding}");
        }
        if !outside.is_empty() {
            let _ = writeln!(
                out,
                "applied changes outside the clean crates: {}",
                outside.join(" ")
            );
        }
        Err(format!(
            "{out}the applied branch fails the checks; nothing applied"
        ))
    }

    fn candidate(&self, dir: &Path) -> Result<Vec<String>, String> {
        let head = self.head()?;
        let branch = Mirror(self.repo.clone());
        unpack(&branch, &head, &[export::CLEAN], dir)?;
        let packages = export::clean_crates(dir)?;
        let roots: Vec<&str> = export::entries(export::Role::Implementer)
            .into_iter()
            .filter(|root| *root != export::CLEAN)
            .collect();
        let listing = branch.text(
            &[
                &["ls-tree", "-r", "-z", "--name-only", &head, "--"][..],
                &roots,
            ]
            .concat(),
        )?;
        let carried = export::carried_files(&listing);
        if !carried.is_empty() {
            let carried: Vec<&str> = carried.iter().map(String::as_str).collect();
            unpack(&branch, &head, &carried, dir)?;
        }
        export::manifest(&self.repo, &head, &packages, dir)?;
        export::vendor(&self.repo, &head, dir)?;
        Ok(packages)
    }

    fn cargo_boxed(
        &self,
        scratch: &Path,
        step: &str,
        env: &[(&str, &str)],
        args: &[&str],
    ) -> Result<std::process::Output, String> {
        let (candidate, target) = (scratch.join("candidate"), scratch.join("target"));
        fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        let mut cell = Sandbox::bare(&candidate, &self.repo, scratch)?;
        cell.mount(&candidate, &candidate, false)?;
        cell.mount(&target, &target, true)?;
        cell.env("CARGO_TARGET_DIR", &target.display().to_string());
        for (key, value) in env {
            cell.env(key, value);
        }
        let mut scratch_hash = DefaultHasher::new();
        scratch.hash(&mut scratch_hash);
        let name = format!(
            "cleanroom-import-{}-{:016x}-{step}",
            std::process::id(),
            scratch_hash.finish()
        );
        let mut command = vec!["cargo"];
        command.extend(args);
        cell.command(&name, &command)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())
    }

    fn clippy(
        &self,
        scratch: &Path,
        before: &str,
        commits: usize,
        out: &mut String,
    ) -> Result<(String, bool), String> {
        let stopped = |out: &mut String, error: String| {
            output(self.repo_git().args(["reset", "-q", "--hard", before]))?;
            Err(format!(
                "{out}the box couldn't lint the export's crates: {error}; nothing applied"
            ))
        };
        let packages = match run::image(&self.repo)
            .and_then(|()| self.candidate(&scratch.join("candidate")))
        {
            Ok(packages) => packages,
            Err(error) => return stopped(out, error),
        };
        let conf = scratch.join("candidate/crates/clean").display().to_string();
        let mut every = Vec::new();
        for p in &packages {
            every.extend(["-p", p.as_str()]);
        }
        let capability = match self.cargo_boxed(
            scratch,
            "capability",
            &[("CLIPPY_CONF_DIR", &conf)],
            &[
                &["clippy", "--frozen"][..],
                &every,
                &["--all-targets", "--no-deps", "--"],
                CAPABILITY,
            ]
            .concat(),
        ) {
            Ok(capability) => capability,
            Err(error) => return stopped(out, error),
        };
        if !capability.status.success() {
            out.push_str(&errors(&capability.stderr));
            output(self.repo_git().args(["reset", "-q", "--hard", before]))?;
            return Err(format!(
                "{out}the capability rule refused the export's crates; nothing applied"
            ));
        }
        let args = [
            &[
                "clippy",
                "--frozen",
                "--keep-going",
                "--all-targets",
                "--no-deps",
            ][..],
            &every,
            &["--", "-D", "warnings"],
        ]
        .concat();
        let lint = match self.cargo_boxed(scratch, "lint", &[], &args) {
            Ok(lint) => lint,
            Err(error) => return stopped(out, error),
        };
        let applied = format!(
            "{}..{}",
            before.get(..9).unwrap_or(before),
            self.head()?.get(..9).unwrap_or_default()
        );
        if !lint.status.success() {
            out.push_str("IMPORT CLIPPY FAIL\n");
            out.push_str(&errors(&lint.stderr));
            let _ = writeln!(
                out,
                "the patches are applied ({applied}): commit a mechanical fix as the root, or git reset --hard {before} and send the change back"
            );
            return Ok((std::mem::take(out), true));
        }
        let _ = writeln!(out, "IMPORT OK {commits} commits, {applied}");
        Ok((std::mem::take(out), false))
    }
}

fn errors(stderr: &[u8]) -> String {
    let mut out = String::new();
    for line in String::from_utf8_lossy(stderr)
        .lines()
        .filter(|l| l.starts_with("error") || l.starts_with("warning") || l.contains("-->"))
        .take(20)
    {
        let _ = writeln!(out, "{line}");
    }
    out
}

#[cfg(test)]
mod tests;
