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
    match std::env::var_os("SM_CONTENT") {
        Some(file) => installed(Path::new(&file)),
        None => with_places(rom).map(|bundle| bundle.assets),
    }
}

pub(crate) struct ContentWithPlaces {
    pub(crate) assets: Content,
    pub(crate) places: Places,
}

pub(crate) fn with_places(rom: &Rom) -> Result<ContentWithPlaces, Outcome> {
    let import::ImportedContent {
        content: assets,
        places,
    } = import::content(rom).map_err(|refused| data_failure(None, &refused.record))?;
    let Some(file) = std::env::var_os("SM_CONTENT") else {
        return Ok(ContentWithPlaces { assets, places });
    };
    let loaded = installed(Path::new(&file))?;
    if loaded == assets {
        Ok(ContentWithPlaces {
            assets: loaded,
            places,
        })
    } else {
        Err(data_failure(
            None,
            "installed content disagrees with the cartridge",
        ))
    }
}

fn installed(file: &Path) -> Result<Content, Outcome> {
    let bytes = content_cache::read_base(file).map_err(installed_refusal)?;
    data::cache::decode(content_cache::CARTRIDGE, &bytes).map_err(installed_refusal)
}

fn installed_refusal(fault: impl std::fmt::Debug) -> Outcome {
    data_failure(
        None,
        &format!("installed content {}", super::failure_text(&fault)),
    )
}

#[cfg(test)]
pub(crate) mod pages;
