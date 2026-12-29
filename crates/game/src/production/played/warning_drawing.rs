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

#[derive(Debug, PartialEq, Eq)]
pub struct TextColours {
    live: [[Colour; 3]; 2],
    published: [[Colour; 3]; 2],
}

impl Default for TextColours {
    fn default() -> Self {
        Self {
            live: std::array::repeat(std::array::repeat(Colour::BLACK)),
            published: std::array::repeat(std::array::repeat(Colour::BLACK)),
        }
    }
}

impl TextColours {
    pub fn advance(&mut self, palette: &Palettes, timing: Timing) -> Result<(), Fault> {
        self.live = [
            row(palette, ENGLISH).ok_or(Fault::Actor(ActorFault::WARNING_STATE))?,
            row(palette, HEADING).ok_or(Fault::Actor(ActorFault::WARNING_STATE))?,
        ];
        if timing.is_publishing() {
            self.published = self.live;
        }
        Ok(())
    }

    #[must_use]
    pub const fn live(&self) -> [[Colour; 3]; 2] {
        self.live
    }

    #[must_use]
    pub const fn published(&self) -> [[Colour; 3]; 2] {
        self.published
    }
}

fn row(palette: &Palettes, span: std::ops::Range<usize>) -> Option<[Colour; 3]> {
    let render::Palette(colours) = &palette.current;
    colours.get(span)?.try_into().ok()
}
