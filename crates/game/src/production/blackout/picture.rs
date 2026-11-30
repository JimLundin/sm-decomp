//! Assemble the HUD owner's timer output and keep its queued room picture until NMI.
use super::Fault;
use crate::production::hud::CountdownFigures;
use crate::state::video::{
    BgMode, Brightness, CGRAM_COLOURS, Colour, Layer, NmiBatch, Registers, Video, VramWord,
};
use data::assets::countdown::Figures;
use interface_hud::CountdownPicture;
use serde::{Deserialize, Serialize};
use types::ceres_blackout::{BlackoutLight, TimerSprite};

/// The rotating overlay's queued low-byte writes. E2 preserves the tile graphics in the high lane.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    /// First tilemap word.
    pub start: VramWord,
    /// Four tilemap entries.
    pub tiles: [u8; 4],
}

impl Platform {
    pub(in crate::production) fn publish(self, video: &mut Video) -> Result<(), Fault> {
        let words = video
            .memory
            .vram
            .get_mut(usize::from(self.start.0)..)
            .and_then(<[_]>::first_chunk_mut::<4>)
            .ok_or(Fault::Picture)?;
        for (word, tile) in words.iter_mut().zip(self.tiles) {
            *word = (*word & 0xff00) | u16::from(tile);
        }
        Ok(())
    }
}

pub(super) fn draw(
    batch: &mut NmiBatch,
    figures: &Figures,
    picture: CountdownPicture,
) -> Result<Vec<TimerSprite>, Fault> {
    let (count, draw) = CountdownFigures::new(figures)
        .map_err(|_| Fault::Picture)?
        .sprites(picture)
        .ok_or(Fault::Timer)?;
    for (i, _) in draw.pieces.iter().enumerate() {
        if let Some(high) = batch.oam.high.get_mut(i / 4) {
            *high &= !(3 << ((i % 4).wrapping_mul(2)));
        }
    }
    batch.restart_sprites();
    batch.draw_counted(count, &draw).map_err(Fault::Sprites)?;
    Ok(draw
        .pieces
        .iter()
        .map(|piece| TimerSprite(piece.look.word()))
        .collect())
}

/// The colours a requested NMI shows: the palette buffer it uploads whole.
pub(super) fn colours(cgram: &[Colour; CGRAM_COLOURS]) -> Result<types::Palette, Fault> {
    let mut palette = types::Palette([types::Colour::BLACK; types::PALETTE_SLOTS]);
    for (slot, word) in palette.0.iter_mut().zip(cgram) {
        *slot = types::Colour::new(word.0).ok_or(Fault::Picture)?;
    }
    Ok(palette)
}

pub(super) fn light(registers: &mut Registers, light: BlackoutLight) {
    registers.forced_blank = light == BlackoutLight::ForcedBlank;
    registers.brightness = Brightness(match light {
        BlackoutLight::ForcedBlank => 0,
        BlackoutLight::Lit(level) => level.get(),
    });
}

pub(super) fn sprites_only(registers: &mut Registers) {
    registers.mode = BgMode(9);
    registers.main_screen = crate::state::video::Layers::default();
    registers.main_screen.insert(Layer::Objects);
    registers.sub_screen = crate::state::video::Layers::default();
    registers.main_window_mask = crate::state::video::Layers::default();
    registers.sub_window_mask = crate::state::video::Layers::default();
    registers.colour_math.layers = crate::state::video::ColourMathLayers::default();
    registers.colour_math.select = crate::state::video::ColourMathSelect::default();
}
