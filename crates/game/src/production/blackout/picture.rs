use super::Fault;
use crate::exact::oam::attributes;
use crate::production::hud::countdown_art;
use crate::state::video::{CGRAM_COLOURS, CgramWord, NmiBatch, Video, VramWord};
use data::assets::countdown::Figures;
use hud::{CountdownContribution, CountdownPicture};
use render::budget::{Rules, SlotsUsed};
use scenes::blackout::TimerSprite;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    pub start: VramWord,
    pub tiles: [u8; 4],
}

impl Platform {
    pub(in crate::production) fn publish(self, video: &mut Video) -> Result<(), Fault> {
        crate::exact::encode::room::platform(video, self.start, self.tiles).ok_or(Fault::Picture)
    }
}

pub(super) fn draw(
    batch: &mut NmiBatch,
    figures: &Figures,
    picture: CountdownPicture,
) -> Result<Vec<TimerSprite>, Fault> {
    let art = countdown_art(figures).map_err(|_| Fault::Picture)?;
    let planned = picture
        .sprite_contribution(|| Ok::<_, Fault>(&art), Rules::REFERENCE, SlotsUsed::NONE)
        .map_err(|_| Fault::Timer)?;
    let CountdownContribution::Placed(placed) = planned else {
        return Err(Fault::Timer);
    };
    let layout = picture.layout(&art.pieces()).ok_or(Fault::Timer)?;
    batch
        .write_sprite_group(&placed, 0..placed.writes.len())
        .map_err(Fault::Sprites)?;
    // The handoff describes every intended piece, including any capped suffix.
    Ok(layout
        .figures
        .iter()
        .flat_map(|part| art.of(part.figure).pieces())
        .map(|piece| {
            let mut look = attributes(piece.look);
            look.palette = layout.colours.number();
            TimerSprite(look.word())
        })
        .collect())
}

pub(super) fn colours(cgram: &[CgramWord; CGRAM_COLOURS]) -> Result<render::Palette, Fault> {
    let mut palette = render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]);
    for (slot, word) in palette.0.iter_mut().zip(cgram) {
        *slot = render::Colour::new(word.0).ok_or(Fault::Picture)?;
    }
    Ok(palette)
}
