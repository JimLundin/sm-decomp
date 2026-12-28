use render::budget::{Draw, Pieces, Placing, SlotsUsed};
use render::budget::{PastTheReach, Placement, Rules};
use render::sprite::SpriteLayer;

use crate::exact::oam::Unencodable;
use crate::intent::SpriteDraw;
use crate::state::video::NmiBatch;

pub const NO_SLOTS: SlotsUsed = SlotsUsed::NONE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    PastTheReach,
    InvalidCursor,
    Unencodable(Unencodable),
    Pieces,
    LeftoverPastTheEnd,
}

impl NmiBatch {
    pub const fn restart_sprites(&mut self) {
        render::budget::begin_frame(&mut self.sprites);
    }

    #[must_use]
    pub fn reaches_the_table_end(&self, draw: &SpriteDraw) -> bool {
        let Ok(pieces) = u16::try_from(draw.pieces.len()) else {
            return true;
        };
        Rules::REFERENCE
            .slots
            .reaches_the_end(self.sprites, Pieces(pieces))
    }

    pub fn draw_sprites(&mut self, placing: Placing, draw: &SpriteDraw) -> Result<(), Refusal> {
        let group = self.plan_sprite_draw(draw, placing, SpriteLayer::SceneObjects)?;
        self.append_sprite_writes(&group)
    }

    pub(crate) const fn is_cursor_admitted(&self) -> bool {
        let SlotsUsed(used) = self.sprites;
        SlotsUsed::restore(Rules::REFERENCE, used).is_ok()
    }

    pub fn finalise_oam(&mut self) -> Result<(), Refusal> {
        let cleanup = render::budget::finish_checked(Rules::REFERENCE, &mut self.sprites)
            .map_err(|_| Refusal::InvalidCursor)?;
        if let Some(hidden) = cleanup {
            self.oam.hide(hidden.first.get()..=hidden.last.get());
        }
        Ok(())
    }

    pub fn write_clipped_puff_x(&mut self, x: u8) -> Result<(), Refusal> {
        let mut next = self.sprites;
        let drawn = render::budget::draw(Rules::REFERENCE, &mut next, Draw::Lone)
            .map_err(|PastTheReach| Refusal::PastTheReach)?;
        match drawn.placements.first() {
            Some(&Placement::Slot(slot)) => self.oam.write_x(slot, x).map_err(Refusal::Unencodable),
            Some(Placement::Beyond(_)) | None => Err(Refusal::LeftoverPastTheEnd),
        }
    }
}

#[cfg(test)]
mod tests;
