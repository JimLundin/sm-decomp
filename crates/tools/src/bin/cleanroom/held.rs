//! Whether a gate is running in a worktree, so an import there would change the files it checks.
//! A running gate holds an exclusive lock on the pid file in the worktree's git folder and has
//! written its pid there. The kernel drops the lock when the gate dies however it dies, so a file
//! a killed gate left behind holds no lock and names nothing, even once its pid is reused.

use std::fs::{self, File, TryLockError};
use std::path::Path;

use crate::process::{host_git, output};

/// The gate running in `worktree`, if one is, as its pid and command line.
pub fn running_gate(worktree: &Path) -> Result<Option<String>, String> {
    let place = output(host_git(worktree).args([
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "gate.pid",
    ]))?;
    let place = place.trim();
    let Ok(file) = File::open(place) else {
        return Ok(None);
    };
    match file.try_lock_shared() {
        Ok(()) => Ok(None),
        Err(TryLockError::WouldBlock) => {
            let pid = fs::read_to_string(place).map_err(|e| format!("{place}: {e}"))?;
            let pid = pid.trim();
            let command = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let command = String::from_utf8_lossy(&command).replace('\0', " ");
            Ok(Some(format!("{pid} ({})", command.trim_end())))
        }
        Err(TryLockError::Error(e)) => Err(format!("{place}: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn only_a_locked_pid_file_holds_its_worktree() {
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
        let mut other = Command::new("sleep").arg("30").spawn().unwrap();
        let pidfile = dir.join(".git/gate.pid");
        fs::write(&pidfile, format!("{}\n", other.id())).unwrap();
        assert_eq!(
            running_gate(&dir).unwrap(),
            None,
            "a live process that isn't a gate"
        );
        let lock = File::open(&pidfile).unwrap();
        lock.lock().unwrap();
        assert_eq!(
            running_gate(&dir).unwrap(),
            Some(format!("{} (sleep 30)", other.id()))
        );
        drop(lock);
        assert_eq!(running_gate(&dir).unwrap(), None, "a gate that died");
        other.kill().unwrap();
        other.wait().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
