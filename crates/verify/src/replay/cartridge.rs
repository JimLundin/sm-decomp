use std::path::Path;

use data::assets::Content;
use import::Places;
use import::rom::Rom;

use super::{data_failure, result::Outcome};

pub(crate) fn open(path: &Path) -> Result<Rom, Outcome> {
    let bytes = std::fs::read(path).map_err(|_| data_failure(None, "player ROM file"))?;
    Rom::new(bytes).map_err(|_| data_failure(None, "player ROM pin"))
}

pub(crate) fn load(path: &Path) -> Result<Content, Outcome> {
    from_rom(&open(path)?)
}

pub(crate) fn from_rom(rom: &Rom) -> Result<Content, Outcome> {
    with_places(rom).map(|(records, _)| records)
}

pub(crate) fn with_places(rom: &Rom) -> Result<(Content, Places), Outcome> {
    import::content(rom).map_err(|refused| data_failure(None, &refused.record))
}
