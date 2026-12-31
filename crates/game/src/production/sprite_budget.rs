use render::budget::{Draw, Pieces, Placing, SlotsUsed};
use render::budget::{PastTheReach, Placement};
use render::sprite::SpriteLayer;

use crate::exact::sprites::Unencodable;
use crate::intent::SpriteDraw;
use crate::state::video::NmiBatch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    PastTheReach,
    InvalidCursor,
    NoOwnerSet(render::NoOwnerSet),
    Unencodable(Unencodable),
    Pieces,
    PastTheEnd,
}

impl NmiBatch {
    pub const fn restart_sprites(&mut self) {
        self.sprites.used.begin_frame();
    }

    #[must_use]
    pub fn is_overflowing(&self, draw: &SpriteDraw) -> bool {
        let Ok(pieces) = u16::try_from(draw.pieces.len()) else {
            return true;
        };
        self.sprites
            .rules
            .slots
            .can_reach_end(self.sprites.used, Pieces(pieces))
    }

    pub fn draw_sprites(&mut self, placing: Placing, draw: &SpriteDraw) -> Result<(), Refusal> {
        let group = self.plan_sprite_draw(draw, placing, SpriteLayer::SceneObjects)?;
        self.append_sprite_writes(&group)
    }

    pub(crate) const fn is_cursor_admitted(&self) -> bool {
        let SlotsUsed(used) = self.sprites.used;
        SlotsUsed::restore(self.sprites.rules, used).is_ok()
    }

    pub fn finalise_oam(&mut self) -> Result<(), Refusal> {
        self.check_sprite_table()?;
        let cleanup = render::budget::finish_checked(self.sprites.rules, &mut self.sprites.used)
            .map_err(|_| Refusal::InvalidCursor)?;
        self.hide_unused_sprites(cleanup);
        self.hide_sprite_tail();
        Ok(())
    }

    pub fn write_puff_x(&mut self, x: u8) -> Result<(), Refusal> {
        self.check_sprite_table()?;
        let mut next = self.sprites.used;
        let drawn = render::budget::draw(self.sprites.rules, &mut next, Draw::Lone)
            .map_err(|PastTheReach| Refusal::PastTheReach)?;
        match drawn.placements.first() {
            Some(&Placement::Slot(slot)) => self.oam.write_x(slot, x).map_err(Refusal::Unencodable),
            Some(Placement::Beyond(_)) | None => Err(Refusal::PastTheEnd),
        }
    }
}

#[cfg(test)]
mod tests;
