use app::playback;
use game::production::Production;
use std::io::Write;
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

const USAGE: &str = "usage: super-metroid --check-content [LOOK] | --headless MOVIE TIMING [LOOK]";

fn load(look: Option<&Path>) -> Result<Production, String> {
    let file = data::cache::path().map_err(|fault| format!("cache location {fault:?}"))?;
    Production::load(&file, look).map_err(|fault| failure(&file, look, &fault))
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().ok_or_else(|| "UnsupportedPowerOn".to_owned())?;
    let paths: Vec<_> = args.map(PathBuf::from).collect();
    match paths.as_slice() {
        [] | [_] if mode == "--check-content" => {
            let _ = load(paths.first().map(PathBuf::as_path))?;
            Ok(())
        }
        [movie, schedule, look @ ..] if mode == "--headless" && look.len() <= 1 => {
            let mut game = load(look.first().map(PathBuf::as_path))?;
            let held = playback::play(&mut game, movie, schedule, |_, _| {})?;
            writeln!(
                std::io::stdout(),
                "held through cut {held}, end of schedule"
            )
            .map_err(|error| error.to_string())
        }
        _ => Err(USAGE.to_owned()),
    }
}
