use game::production::Production;
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let Some(mode) = args.next() else {
        return Err("UnsupportedPowerOn".to_owned());
    };
    let look = args.next().map(PathBuf::from);
    if mode != "--check-content" || args.next().is_some() {
        return Err("usage: super-metroid --check-content [LOOK]".to_owned());
    }
    let file = data::cache::path().map_err(|fault| format!("cache location {fault:?}"))?;
    let _ = Production::load(&file, look.as_deref()).map_err(|fault| {
        let input = match fault {
            game::content::LoadFault::Pack(_) | game::content::LoadFault::Look(_) => {
                look.as_ref().unwrap_or(&file)
            }
            game::content::LoadFault::Base(_) | game::content::LoadFault::Content(_) => &file,
        };
        format!("{} {fault:?}", input.display())
    })?;
    Ok(())
}
