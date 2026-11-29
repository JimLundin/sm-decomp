//! Whether a gate is running in a worktree, so an import there would change the files it checks:
//! the gate's pid file in the worktree's git folder names a live process.

use std::fs;
use std::path::Path;

use crate::process::{host_git, output};

/// The pid of the gate running in `worktree`, if one is.
pub fn running_gate(worktree: &Path) -> Result<Option<u32>, String> {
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
        .filter(|pid| *pid != std::process::id() && Path::new(&format!("/proc/{pid}")).is_dir()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn a_live_gate_holds_its_worktree_and_a_dead_one_does_not() {
        let dir = std::env::temp_dir().join(format!("held-gate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(
            Command::new("git")
                .args(["init", "-q"])
                .arg(&dir)
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(running_gate(&dir).unwrap(), None);
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        fs::write(dir.join(".git/gate.pid"), format!("{}\n", child.id())).unwrap();
        assert_eq!(running_gate(&dir).unwrap(), Some(child.id()));
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(running_gate(&dir).unwrap(), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
