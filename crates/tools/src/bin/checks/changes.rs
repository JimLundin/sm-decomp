use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, PartialEq, Eq)]
pub struct Added {
    pub path: String,
    pub line: usize,
    pub text: String,
}

fn rust(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "rs")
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

pub fn rust_files(directory: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    let mut paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{}: {e}", directory.display()))?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            rust_files(&path, out)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

pub fn test_file(path: &str) -> bool {
    path.ends_with("/tests.rs") || path.ends_with("_tests.rs") || path.contains("/tests/")
}

pub fn merge_base(root: &Path, base: &str) -> Result<String, String> {
    Ok(git(root, &["merge-base", base, "HEAD"])?.trim().to_owned())
}

pub fn parse_diff(diff: &str) -> Vec<Added> {
    let mut added = Vec::new();
    let mut path: Option<String> = None;
    let mut next = 0_usize;
    let mut header = false;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            header = true;
            path = None;
        } else if header && let Some(new) = line.strip_prefix("+++ ") {
            path = new.strip_prefix("b/").map(str::to_owned);
        } else if let Some(hunk) = line.strip_prefix("@@ ") {
            header = false;
            next = hunk
                .split(' ')
                .find_map(|range| range.strip_prefix('+'))
                .and_then(|range| range.split(',').next())
                .and_then(|start| start.parse().ok())
                .unwrap_or(0);
        } else if !header && let (Some(text), Some(path)) = (line.strip_prefix('+'), &path) {
            added.push(Added {
                path: path.clone(),
                line: next,
                text: text.to_owned(),
            });
            next = next.saturating_add(1);
        }
    }
    added
}

pub fn added(root: &Path, base: &str, directories: &[&str]) -> Result<Vec<Added>, String> {
    let mut args = vec![
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-renames",
        "-U0",
        base,
        "--",
    ];
    args.extend(directories);
    let mut lines = parse_diff(&git(root, &args)?);
    let mut untracked = vec!["ls-files", "-z", "--others", "--exclude-standard", "--"];
    untracked.extend(directories);
    for path in git(root, &untracked)?.split('\0').filter(|p| !p.is_empty()) {
        let text = fs::read_to_string(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        lines.extend((1_usize..).zip(text.lines()).map(|(line, text)| Added {
            path: path.to_owned(),
            line,
            text: text.to_owned(),
        }));
    }
    lines.retain(|line| rust(&line.path));
    Ok(lines)
}

pub fn changed_paths(root: &Path, base: &str, directory: &str) -> Result<BTreeSet<String>, String> {
    let changed = git(
        root,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-ext-diff",
            "--no-renames",
            "--diff-filter=d",
            base,
            "--",
            directory,
        ],
    )?;
    let untracked = git(
        root,
        &[
            "ls-files",
            "-z",
            "--others",
            "--exclude-standard",
            "--",
            directory,
        ],
    )?;
    Ok(changed
        .split('\0')
        .chain(untracked.split('\0'))
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect())
}

pub fn places(added: &[Added]) -> BTreeSet<(&str, usize)> {
    added
        .iter()
        .map(|line| (line.path.as_str(), line.line))
        .collect()
}

pub fn files_at(
    root: &Path,
    commit: &str,
    directories: &[&str],
) -> Result<Vec<(String, String)>, String> {
    let mut args = vec!["ls-tree", "-r", "-z", "--name-only", commit, "--"];
    args.extend(directories);
    let paths: Vec<String> = git(root, &args)?
        .split('\0')
        .filter(|path| rust(path))
        .map(str::to_owned)
        .collect();
    let request = paths.iter().fold(String::new(), |mut request, path| {
        let _ = writeln!(request, "{commit}:{path}");
        request
    });
    let mut child = Command::new("git")
        .current_dir(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git cat-file: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("git cat-file: no stdin")?;
    let writer =
        std::thread::spawn(move || std::io::Write::write_all(&mut stdin, request.as_bytes()));
    let mut out = Vec::new();
    child
        .stdout
        .take()
        .ok_or("git cat-file: no stdout")?
        .read_to_end(&mut out)
        .map_err(|e| format!("git cat-file: {e}"))?;
    writer
        .join()
        .map_err(|_| "git cat-file: the writer failed")?
        .map_err(|e| format!("git cat-file: {e}"))?;
    child.wait().map_err(|e| format!("git cat-file: {e}"))?;
    let mut files = Vec::new();
    let mut rest = out.as_slice();
    for path in paths {
        let header_end = rest
            .iter()
            .position(|&byte| byte == b'\n')
            .ok_or("git cat-file: short output")?;
        let (header, after) = rest.split_at(header_end);
        let size: usize = String::from_utf8_lossy(header)
            .rsplit(' ')
            .next()
            .and_then(|size| size.parse().ok())
            .ok_or_else(|| format!("git cat-file: {path}: unreadable header"))?;
        let body = after
            .get(1..size.saturating_add(1))
            .ok_or("git cat-file: short output")?;
        files.push((path, String::from_utf8_lossy(body).into_owned()));
        rest = after.get(size.saturating_add(2)..).unwrap_or_default();
    }
    Ok(files)
}

pub fn file_at(root: &Path, commit: &str, path: &str) -> Result<Option<String>, String> {
    if git(root, &["ls-tree", "--name-only", commit, "--", path])?.is_empty() {
        return Ok(None);
    }
    git(root, &["show", &format!("{commit}:{path}")]).map(Some)
}

#[cfg(test)]
mod tests;
