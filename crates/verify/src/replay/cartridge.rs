use std::{path::Path, sync::OnceLock};

use data::assets::Content;
use import::Places;
use import::reader::Refused;
use import::rom::Rom;

use super::{data_failure, result::Outcome};

pub(super) fn open(path: &Path) -> Result<Rom, Outcome> {
    let bytes = std::fs::read(path).map_err(|_| data_failure(None, "player ROM file"))?;
    Rom::new(bytes).map_err(|_| data_failure(None, "player ROM pin"))
}

pub(super) fn load(path: &Path) -> Result<&'static Content, Outcome> {
    from_rom(&open(path)?)
}

pub(super) fn from_rom(rom: &Rom) -> Result<&'static Content, Outcome> {
    with_places(rom).map(|(records, _)| records)
}

pub(super) fn with_places(rom: &Rom) -> Result<&'static (Content, Places), Outcome> {
    static VANILLA: OnceLock<Result<(Content, Places), Refused>> = OnceLock::new();
    VANILLA
        .get_or_init(|| import::content(rom))
        .as_ref()
        .map_err(|refused| data_failure(None, &refused.record))
}
