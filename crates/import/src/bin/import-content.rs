use std::io::Write;
use std::path::PathBuf;

use import::{cache, rom::Rom};

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let (Some(rom), None) = (args.next(), args.next()) else {
        return Err("usage: import-content ROM".to_owned());
    };
    let file = data::cache::path().map_err(|fault| format!("cache location {fault:?}"))?;
    let image = std::fs::read(PathBuf::from(rom)).map_err(|error| error.to_string())?;
    let imported = Rom::new(image).map_err(|error| format!("unsupported cartridge {error:?}"))?;
    cache::install(&imported, &file).map_err(|error| format!("content import {error:?}"))?;
    writeln!(std::io::stdout(), "{}", file.display()).map_err(|error| error.to_string())
}
