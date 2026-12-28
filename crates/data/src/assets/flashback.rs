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
    let first_missing = clip
        .steps()
        .iter()
        .filter_map(|step| match step {
            Step::Show { shows, .. } => image(shows).copied(),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        })
        .find(|&index| picture(sheet, index).is_none());
    match first_missing {
        Some(index) => Err(missing(index)),
        None => Ok(()),
    }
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
