use super::InvalidContent;
use crate::spritemap::Spritemap;
use scenes::flashback::{ClipImage, EncounterContent};

pub type Scene = super::Scene<EncounterContent, Art>;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Art {
    pub brain: Vec<Spritemap>,
    pub ring: Vec<Spritemap>,
    pub small_burst: Vec<Spritemap>,
    pub large_burst: Vec<Spritemap>,
}

#[must_use]
pub fn picture(art: &[Spritemap], image: ClipImage) -> Option<&Spritemap> {
    art.get(image.picture_index()?)
        .filter(|picture| !picture.entries.is_empty())
}

fn require_pictures<'clip>(
    images: impl IntoIterator<Item = &'clip ClipImage>,
    sheet: &[Spritemap],
) -> Result<(), ClipImage> {
    let first_missing = images
        .into_iter()
        .find(|&&index| picture(sheet, index).is_none());
    match first_missing {
        Some(&index) => Err(index),
        None => Ok(()),
    }
}

impl Scene {
    pub(super) fn validate(&self) -> Result<(), InvalidContent> {
        let clips = &self.scene;
        let art = &self.art;
        require_pictures(clips.brain.shown(), &art.brain)
            .map_err(InvalidContent::FlashbackBrain)?;
        require_pictures(clips.ring.shown().map(|ring| &ring.image), &art.ring)
            .map_err(InvalidContent::FlashbackRing)?;
        require_pictures(
            clips.small_burst.shown().filter_map(Option::as_ref),
            &art.small_burst,
        )
        .map_err(InvalidContent::SmallBurst)?;
        require_pictures(
            clips.large_burst.shown().filter_map(Option::as_ref),
            &art.large_burst,
        )
        .map_err(InvalidContent::LargeBurst)
    }
}
