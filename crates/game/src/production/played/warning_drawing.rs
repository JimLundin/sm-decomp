use super::passage::Timing;
use super::{Fault, warning::Output};
use crate::exact::ridley_warning;
use crate::production::played::station::ActorFault;
use render::Colour;
use render::Palettes;

pub(super) fn publish(vram: &mut Vec<u16>, warning: Option<&Output>) -> Result<(), Fault> {
    let Some(warning) =
        warning.filter(|warning| !warning.art.is_empty() || !warning.text.is_empty())
    else {
        return Ok(());
    };
    let mut updated = vram.clone();
    for patch in &warning.art {
        ridley_warning::sheet(&mut updated, patch)
            .ok_or(Fault::Actor(ActorFault::WARNING_STATE))?;
    }
    for glyph in &warning.text {
        ridley_warning::letter(&mut updated, glyph)
            .ok_or(Fault::Actor(ActorFault::WARNING_STATE))?;
    }
    *vram = updated;
    Ok(())
}

const ENGLISH: std::ops::Range<usize> = 81..84;
const HEADING: std::ops::Range<usize> = 97..100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextColours {
    live: [[Colour; 3]; 2],
    published: [[Colour; 3]; 2],
}

impl Default for TextColours {
    fn default() -> Self {
        Self {
            live: [[Colour::BLACK; 3]; 2],
            published: [[Colour::BLACK; 3]; 2],
        }
    }
}

impl TextColours {
    pub fn advance(&mut self, palette: &Palettes, timing: Timing) -> Result<(), Fault> {
        self.live = [
            row(palette, ENGLISH).ok_or(Fault::Actor(ActorFault::WARNING_STATE))?,
            row(palette, HEADING).ok_or(Fault::Actor(ActorFault::WARNING_STATE))?,
        ];
        if timing.publishes() {
            self.published = self.live;
        }
        Ok(())
    }

    #[must_use]
    pub const fn values(&self) -> ([[Colour; 3]; 2], [[Colour; 3]; 2]) {
        (self.live, self.published)
    }
}

fn row(palette: &Palettes, span: std::ops::Range<usize>) -> Option<[Colour; 3]> {
    palette.current.0.get(span)?.try_into().ok()
}
