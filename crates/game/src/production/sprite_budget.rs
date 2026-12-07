use sprite_budget::{PastTheReach, Placement, Rules};
use types::sprite_budget::{Draw, Pieces, Placing, SlotsUsed};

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
        sprite_budget::begin_frame(&mut self.sprites);
    }

    #[must_use]
    pub fn reaches_the_table_end(&self, draw: &SpriteDraw) -> bool {
        u16::try_from(draw.pieces.len()).ok().is_none_or(|pieces| {
            Rules::REFERENCE
                .slots
                .reaches_the_end(self.sprites, Pieces(pieces))
        })
    }

    pub fn draw_sprites(&mut self, placing: Placing, draw: &SpriteDraw) -> Result<(), Refusal> {
        self.place_draws(&runs(placing, &draw.pieces)?)
    }

    pub fn draw_counted(&mut self, draw: Draw, sprites: &SpriteDraw) -> Result<(), Refusal> {
        let count = match draw {
            Draw::Wrapping(count) | Draw::Capped(count) => usize::from(count.0),
            Draw::Lone => 1,
        };
        if count != sprites.pieces.len() {
            return Err(Refusal::Pieces);
        }
        self.place_draws(&[(draw, sprites.pieces.as_slice())])
    }

    fn place_draws(&mut self, requests: &[(Draw, &[SpritePiece])]) -> Result<(), Refusal> {
        let mut used = self.sprites;
        let mut placed = Vec::new();
        for &(run, pieces) in requests {
            let drawn = sprite_budget::draw(Rules::REFERENCE, &mut used, run)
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
        if let Some(hidden) = sprite_budget::finish_frame(Rules::REFERENCE, &mut self.sprites) {
            self.oam.hide(hidden.first.get()..=hidden.last.get());
        }
    }

    pub fn write_clipped_puff_x(&mut self, x: u8) -> Result<(), Refusal> {
        let mut next = self.sprites;
        let drawn = sprite_budget::draw(Rules::REFERENCE, &mut next, Draw::Lone)
            .map_err(|PastTheReach| Refusal::PastTheReach)?;
        match drawn.placements.first() {
            Some(&Placement::Slot(slot)) => self.oam.write_x(slot, x).map_err(Refusal::Unencodable),
            Some(Placement::Beyond(_)) | None => Err(Refusal::LeftoverPastTheEnd),
        }
    }
}

fn runs(placing: Placing, pieces: &[SpritePiece]) -> Result<Vec<(Draw, &[SpritePiece])>, Refusal> {
    let pictured = |piece: &SpritePiece| placing != Placing::Lone && !is_lone(piece);
    pieces
        .chunk_by(|a, b| pictured(a) && pictured(b))
        .map(|run| {
            let count = Pieces(u16::try_from(run.len()).map_err(|_| Refusal::Pieces)?);
            let draw = match placing {
                _ if !run.first().is_some_and(pictured) => Draw::Lone,
                Placing::Wrapping => Draw::Wrapping(count),
                Placing::Capped => Draw::Capped(count),
                Placing::Lone => Draw::Lone,
            };
            Ok((draw, run))
        })
        .collect()
}

const fn is_lone(piece: &SpritePiece) -> bool {
    matches!(piece.placing, intent::Placing::Lone)
}

#[cfg(test)]
mod tests;
