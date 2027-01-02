use app::playback;
use game::production::Production;
use std::io::Write;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: super-metroid --check-content [LOOK] | --headless MOVIE TIMING [LOOK]";

fn load(look: Option<&Path>) -> Result<Production, String> {
    let file = content_cache::path().map_err(|fault| format!("cache location {fault:?}"))?;
    let bytes = content_cache::read_base(&file)
        .map_err(|fault| format!("{} Base({fault:?})", file.display()))?;
    let mut run = Production::load(content_cache::CARTRIDGE, &bytes)
        .map_err(|fault| format!("{} {fault:?}", file.display()))?;
    if let Some(path) = look {
        let pack = content_cache::read_look(path)
            .map_err(|fault| format!("{} Pack({fault:?})", path.display()))?;
        run.load_look(&pack)
            .map_err(|fault| format!("{} {fault:?}", path.display()))?;
    }
    Ok(run)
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
