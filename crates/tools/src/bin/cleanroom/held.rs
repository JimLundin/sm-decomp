//! Whether another live process holds a worktree, so an import there would change files under it:
//! a gate whose pid file is in the worktree's git folder, or any process other than this one and
//! its ancestors whose working directory is inside the worktree.

use std::fs;
use std::path::{Path, PathBuf};

use crate::process::{host_git, output};

/// A process that holds a worktree, and how.
#[derive(Debug, PartialEq, Eq)]
pub struct Holder {
    pub pid: u32,
    pub command: String,
    pub how: &'static str,
}

impl std::fmt::Display for Holder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "pid {} ({}), {}", self.pid, self.command, self.how)
    }
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).is_dir()
}

fn command(pid: u32) -> String {
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .map(|name| name.trim().to_owned())
        .unwrap_or_default()
}

fn parent(pid: u32) -> Option<u32> {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("PPid:"))
        .and_then(|ppid| ppid.trim().parse().ok())
}

/// This process and every process it descends from.
fn lineage() -> Vec<u32> {
    let mut found = vec![std::process::id()];
    while let Some(next) = found.last().copied().and_then(parent) {
        if next == 0 || found.contains(&next) {
            break;
        }
        found.push(next);
    }
    found
}

fn gate_holder(worktree: &Path, own: &[u32]) -> Result<Option<Holder>, String> {
    let place = output(host_git(worktree).args([
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "gate.pid",
    ]))?;
    let Ok(text) = fs::read_to_string(place.trim()) else {
        return Ok(None);
    };
    Ok(text
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|pid| alive(*pid) && !own.contains(pid))
        .map(|pid| Holder {
            pid,
            command: command(pid),
            how: "its gate is running there",
        }))
}

fn cwd_holder(worktree: &Path, own: &[u32]) -> Option<Holder> {
    let entries = fs::read_dir("/proc").ok()?;
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| !own.contains(pid))
        .find(|pid| {
            fs::read_link(format!("/proc/{pid}/cwd"))
                .is_ok_and(|cwd: PathBuf| cwd.starts_with(worktree))
        })
        .map(|pid| Holder {
            pid,
            command: command(pid),
            how: "it works in that folder",
        })
}

/// The first live process other than this one and its ancestors that holds `worktree`.
pub fn holder(worktree: &Path) -> Result<Option<Holder>, String> {
    let worktree = worktree
        .canonicalize()
        .map_err(|e| format!("{}: {e}", worktree.display()))?;
    let own = lineage();
    if let Some(gate) = gate_holder(&worktree, &own)? {
        return Ok(Some(gate));
    }
    Ok(cwd_holder(&worktree, &own))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};

    struct Running(Child);

    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn worktree(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("held-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let init = Command::new("git").arg("init").arg("-q").arg(&dir).status();
        assert!(init.unwrap().success());
        dir.canonicalize().unwrap()
    }

    fn sleeping(cwd: &Path) -> Running {
        Running(
            Command::new("sleep")
                .arg("30")
                .current_dir(cwd)
                .spawn()
                .unwrap(),
        )
    }

    #[test]
    fn an_idle_worktree_is_not_held() {
        let dir = worktree("idle");
        assert_eq!(holder(&dir).unwrap(), None);
    }

    #[test]
    fn a_process_working_inside_holds_it() {
        let dir = worktree("cwd");
        fs::create_dir_all(dir.join("crates")).unwrap();
        let child = sleeping(&dir.join("crates"));
        let found = holder(&dir).unwrap().unwrap();
        assert_eq!(found.pid, child.0.id());
        assert_eq!(found.how, "it works in that folder");
    }

    #[test]
    fn a_live_gate_holds_it_and_a_dead_one_does_not() {
        let dir = worktree("gate");
        let elsewhere = std::env::temp_dir();
        let child = sleeping(&elsewhere);
        let pidfile = dir.join(".git/gate.pid");
        fs::write(&pidfile, format!("{}\n", child.0.id())).unwrap();
        let found = holder(&dir).unwrap().unwrap();
        assert_eq!(found.pid, child.0.id());
        assert_eq!(found.how, "its gate is running there");
        drop(child);
        assert_eq!(holder(&dir).unwrap(), None);
    }

    #[test]
    fn this_process_and_its_ancestors_never_hold_it() {
        let own = lineage();
        assert_eq!(own.first().copied(), Some(std::process::id()));
        assert!(own.len() > 1);
    }
}
