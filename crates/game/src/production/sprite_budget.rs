use render::budget::{Draw, Pieces, Placing, SlotsUsed};
use render::budget::{PastTheReach, Placement, Rules, TooManyPieces};

use crate::exact::oam::Unencodable;
use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::state::video::{NmiBatch, Oam};

pub const NO_SLOTS: SlotsUsed = SlotsUsed::NONE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    PastTheReach,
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
        let lone = |piece: &SpritePiece| matches!(piece.placing, intent::Placing::Lone);
        let draws = render::budget::picture_draws(placing, &draw.pieces, lone)
            .map_err(|TooManyPieces| Refusal::Pieces)?;
        self.place_draws(&draws)
    }

    pub fn draw_counted(&mut self, draw: Draw, sprites: &SpriteDraw) -> Result<(), Refusal> {
        if usize::from(draw.pieces().0) != sprites.pieces.len() {
            return Err(Refusal::Pieces);
        }
        self.place_draws(&[(draw, sprites.pieces.as_slice())])
    }

    fn place_draws(&mut self, requests: &[(Draw, &[SpritePiece])]) -> Result<(), Refusal> {
        let mut used = self.sprites;
        let mut placed = Vec::new();
        for &(run, pieces) in requests {
            let drawn = render::budget::draw(Rules::REFERENCE, &mut used, run)
                .map_err(|PastTheReach| Refusal::PastTheReach)?;
            placed.extend(pieces.iter().zip(drawn.placements));
        }
        for &(piece, placement) in &placed {
            Oam::encodable(piece, placement).map_err(Refusal::Unencodable)?;
        }
        for (piece, placement) in placed {
            self.oam.write(piece, placement);
        }
        self.sprites = used;
        Ok(())
    }

    pub fn finalise_oam(&mut self) {
        if let Some(hidden) = render::budget::finish_frame(Rules::REFERENCE, &mut self.sprites) {
            self.oam.hide(hidden.first.get()..=hidden.last.get());
        }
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
