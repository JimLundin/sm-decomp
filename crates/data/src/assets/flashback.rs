use super::InvalidContent;
use crate::spritemap::Spritemap;
use scenes::flashback::{ClipImage, EncounterContent};
use types::program::{Program, Row, Step, clip::Clip};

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
    art.get(usize::from(image.0.checked_sub(1)?))
        .filter(|picture| !picture.entries.is_empty())
}

fn require_pictures<T: Row>(
    clip: &Program<Clip<T>>,
    sheet: &[Spritemap],
    image: impl Fn(&T) -> Option<&ClipImage>,
    missing: impl FnOnce(ClipImage) -> InvalidContent,
) -> Result<(), InvalidContent> {
    for step in clip.steps() {
        if let Step::Show { shows, .. } = step
            && let Some(index) = image(shows).copied()
            && picture(sheet, index).is_none()
        {
            return Err(missing(index));
        }
    }
    Ok(())
}

impl Scene {
    pub(super) fn validate(&self) -> Result<(), InvalidContent> {
        let clips = &self.scene;
        let art = &self.art;
        require_pictures(
            &clips.brain,
            &art.brain,
            |image| Some(image),
            InvalidContent::FlashbackBrain,
        )?;
        require_pictures(
            &clips.ring,
            &art.ring,
            |ring| Some(&ring.image),
            InvalidContent::FlashbackRing,
        )?;
        require_pictures(
            &clips.small_burst,
            &art.small_burst,
            Option::as_ref,
            InvalidContent::SmallBurst,
        )?;
        require_pictures(
            &clips.large_burst,
            &art.large_burst,
            Option::as_ref,
            InvalidContent::LargeBurst,
        )
    }
}
