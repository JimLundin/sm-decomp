use super::passage::Timing;
use super::{Fault, warning::Output};
use crate::exact::encode::tiles;
use crate::production::played::station::ActorFault;
use crate::state::video::Video;
use render::Colour;
use render::Palettes;

pub(super) fn publish(video: &mut Video, warning: Option<&Output>) -> Result<(), Fault> {
    let Some(active) =
        warning.filter(|candidate| !candidate.art.is_empty() || !candidate.text.is_empty())
    else {
        return Ok(());
    };
    tiles::publish_warning(video, &active.art, &active.text)
        .map_err(|_| Fault::Actor(ActorFault::WARNING_STATE))
}

const ENGLISH: std::ops::Range<usize> = 81..84;
const HEADING: std::ops::Range<usize> = 97..100;

type TextColourRows = [[Colour; 3]; 2];

#[derive(Debug, PartialEq, Eq)]
pub struct TextColours(crate::exact::encode::staged::Staged<TextColourRows, TextColourRows>);

impl Default for TextColours {
    fn default() -> Self {
        let black = std::array::repeat(std::array::repeat(Colour::BLACK));
        Self(crate::exact::encode::staged::Staged {
            prepared: black,
            published: black,
        })
    }
}

impl TextColours {
    pub fn advance(&mut self, palette: &Palettes, timing: Timing) -> Result<(), Fault> {
        let rows = [
            row(palette, ENGLISH).ok_or(Fault::Actor(ActorFault::WARNING_STATE))?,
            row(palette, HEADING).ok_or(Fault::Actor(ActorFault::WARNING_STATE))?,
        ];
        self.0.install(Some(rows), timing.publishes);
        Ok(())
    }

    #[must_use]
    pub const fn live(&self) -> TextColourRows {
        self.0.prepared
    }

    #[must_use]
    pub const fn published(&self) -> TextColourRows {
        self.0.published
    }
}

fn row(palette: &Palettes, span: std::ops::Range<usize>) -> Option<[Colour; 3]> {
    let render::Palette(colours) = &palette.current;
    colours.get(span)?.try_into().ok()
}
