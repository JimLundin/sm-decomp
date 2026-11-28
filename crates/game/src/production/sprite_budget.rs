//! The engine's wiring of the sprite budget model (`game_sprite_budget`): each frame's draws
//! hand the model their placing and piece counts, and the encoder writes each piece where the
//! model places it.
//!
//! The engine holds the model's State, the slots used so far, as [`NmiBatch::sprites`]. A draw
//! is validated whole before it commits: the model steps a copy of that State, the encoder checks
//! every placement, and only then are the bytes written and the State moved on.

use canonical::model::{Model, Pinned};
use game_sprite_budget::{PastTheReach, Placement, Rules};
use types::sprite_budget::{Draw, Pieces, Placing, SlotsUsed};

use crate::exact::oam::Unencodable;
use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::state::video::{NmiBatch, Oam};

/// The model's State, the slots used so far this frame, held whole.
pub struct SlotsPin;
impl Pinned for SlotsPin {
    type State = SlotsUsed;
    const NAME: &'static str = "game-sprite-budget";
    const SHAPE: u64 = 0x58D1_DABA_6EC0_2AF7;
}

/// The State before any frame begins: every slot free.
pub const NO_SLOTS: Model<SlotsPin> = Model(SlotsUsed::NONE);

/// Why a draw can't be placed. The draw leaves the frame's sprites as they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The model refuses the draw: the table's reach is used up (`PastTheReachRefused`).
    PastTheReach,
    /// The encoder can't write a placement the model gives.
    Unencodable(Unencodable),
    /// A picture holds more pieces than a draw can count.
    Pieces,
    /// A producer's leftover write lands past the table's end, in its size settings, which the
    /// engine doesn't write.
    LeftoverPastTheEnd,
}

impl NmiBatch {
    /// Spec: `FrameBeginsEmpty`. The frame's drawing starts again from the first slot.
    pub const fn restart_sprites(&mut self) {
        game_sprite_budget::begin_frame(&mut self.sprites.0);
    }

    /// Place `draw`'s pieces by `placing`, in order, and write each where the model places it.
    /// A run of a picture's pieces is one draw of `placing`; a lone piece is a `Lone` draw.
    ///
    /// # Errors
    /// [`Refusal`] when the model refuses a draw or the encoder can't write a placement; the
    /// frame's sprites and the slots used stay as they were.
    pub fn draw_sprites(&mut self, placing: Placing, draw: &SpriteDraw) -> Result<(), Refusal> {
        self.place_draws(&runs(placing, &draw.pieces)?)
    }

    /// Place `sprites`' pieces as the one draw `draw` a producer's model gives, in order, and
    /// write each where the budget places it.
    ///
    /// # Errors
    /// [`Refusal::Pieces`] when the draw doesn't count the pieces given, and [`Refusal`] when
    /// the model refuses it or the encoder can't write a placement; the frame's sprites and the
    /// slots used stay as they were.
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

    /// Place each of `requests`, in order, and write each piece where the model places it.
    fn place_draws(&mut self, requests: &[(Draw, &[SpritePiece])]) -> Result<(), Refusal> {
        let mut used = self.sprites.0;
        let mut placed = Vec::new();
        for &(run, pieces) in requests {
            let drawn = game_sprite_budget::draw(Rules::REFERENCE, &mut used, run)
                .map_err(|PastTheReach| Refusal::PastTheReach)?;
            placed.extend(pieces.iter().zip(drawn.placements));
        }
        for &(piece, placement) in &placed {
            Oam::encodable(piece, placement).map_err(Refusal::Unencodable)?;
        }
        for (piece, placement) in placed {
            self.oam.write(piece, placement);
        }
        self.sprites.0 = used;
        Ok(())
    }

    /// Spec: `LeftoverSlotsShowNothing`. The frame's drawing ends: the slots the model names
    /// show nothing, and the next frame starts from the first slot.
    pub fn finalise_oam(&mut self) {
        if let Some(hidden) =
            game_sprite_budget::finish_frame(Rules::REFERENCE, &mut self.sprites.0)
        {
            self.oam.hide(hidden.first.get()..=hidden.last.get());
        }
    }

    /// A producer's leftover write: a sprite it rejects after starting to place it writes its
    /// horizontal place into the slot the next sprite would take, without taking it.
    ///
    /// # Errors
    /// [`Refusal::LeftoverPastTheEnd`] once the table is full, where the write lands in the
    /// table's size settings; [`Refusal::PastTheReach`] past the table's reach.
    pub fn write_clipped_puff_x(&mut self, x: u8) -> Result<(), Refusal> {
        let mut next = self.sprites.0;
        let drawn = game_sprite_budget::draw(Rules::REFERENCE, &mut next, Draw::Lone)
            .map_err(|PastTheReach| Refusal::PastTheReach)?;
        match drawn.placements.first() {
            Some(&Placement::Slot(slot)) => self.oam.write_x(slot, x).map_err(Refusal::Unencodable),
            Some(Placement::Beyond(_)) | None => Err(Refusal::LeftoverPastTheEnd),
        }
    }
}

/// `pieces` as the model's draws, with the pieces each places: a run of a picture's pieces is
/// one draw of `placing`, and a lone piece, or any piece drawn `Lone`, a `Lone` draw of its own.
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
