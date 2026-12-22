use game::production::Production;
use std::path::{Path, PathBuf};

fn failure(file: &Path, look: Option<&Path>, fault: &game::content::LoadFault) -> String {
    let input = match fault {
        game::content::LoadFault::Pack(_) | game::content::LoadFault::Look(_) => {
            look.unwrap_or(file)
        }
        game::content::LoadFault::Base(_) | game::content::LoadFault::Content(_) => file,
    };
    format!("{} {fault:?}", input.display())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().ok_or_else(|| "UnsupportedPowerOn".to_owned())?;
    let look = args.next().map(PathBuf::from);
    if mode == "--check-content" && args.next().is_none() {
        let file = data::cache::path().map_err(|fault| format!("cache location {fault:?}"))?;
        let _ = Production::load(&file, look.as_deref())
            .map_err(|fault| failure(&file, look.as_deref(), &fault))?;
        Ok(())
    } else {
        Err("usage: super-metroid --check-content [LOOK]".to_owned())
    }
}
