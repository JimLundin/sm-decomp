use render::budget::{Draw, Pieces, SlotsUsed};
use render::budget::{PastTheReach, Placement};

use crate::exact::sprites::Unencodable;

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
        self.begin_sprite_table(self.sprites.rules());
    }

    #[must_use]
    pub const fn is_overflowing(&self, pieces: Pieces) -> bool {
        self.sprites
            .rules()
            .slots
            .can_reach_end(self.sprites.used(), pieces)
    }

    pub(crate) const fn is_cursor_admitted(&self) -> bool {
        let used = self.sprites.used().count();
        SlotsUsed::restore(self.sprites.rules(), used).is_ok()
    }

    pub fn finalise_oam(&mut self) -> Result<(), Refusal> {
        self.check_sprite_table()?;
        let mut used = self.sprites.used();
        let cleanup = render::budget::finish_checked(self.sprites.rules(), &mut used)
            .map_err(|_| Refusal::InvalidCursor)?;
        self.reserve_sprites(used)?;
        self.hide_unused_sprites(cleanup);
        self.hide_sprite_tail();
        Ok(())
    }

    pub fn write_puff_x(&mut self, x: u8) -> Result<(), Refusal> {
        self.check_sprite_table()?;
        let mut next = self.sprites.used();
        let drawn = render::budget::draw(self.sprites.rules(), &mut next, Draw::Lone)
            .map_err(|PastTheReach| Refusal::PastTheReach)?;
        match drawn.placements.first() {
            Some(&Placement::Slot(slot)) => self.oam.write_x(slot, x).map_err(Refusal::Unencodable),
            Some(Placement::Beyond(_)) | None => Err(Refusal::PastTheEnd),
        }
    }
}

#[cfg(test)]
mod tests;
