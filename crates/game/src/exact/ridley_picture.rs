//! The ordinary fight's strictly clipped sprite maps and extended body.

use boss_ceres_ridley::{BabyLook, Drawn, RidleyLook};
use data::assets::ridley_picture::{Art, BodyLooks};
use data::spritemap::Spritemap;
use types::{Pair, Parts, Position, Px, Side};

use crate::intent::{ScreenPoint, SpriteDraw};
use crate::production::sprite_budget::Refusal;
use crate::state::video::NmiBatch;
use types::sprite_budget::Placing;

use super::extended_sprite;

/// A map origin relative to the ordinary room camera.
#[must_use]
pub fn relative(position: Pair<Px>, camera: Position) -> ScreenPoint {
    let axis =
        |position: Px, camera: Px| i32::from(position.0.wrapping_sub(camera.0).cast_signed());
    Pair {
        x: axis(position.x, camera.x.pixel()),
        y: axis(position.y, camera.y.pixel()),
    }
}

/// Append wings, a tail link or baby art, clipping each piece by its top edge.
///
/// # Errors
/// [`Refusal`] when the sprite budget can't place the map.
pub fn append_visible(
    batch: &mut NmiBatch,
    art: &Spritemap,
    origin: ScreenPoint,
    palette: u8,
) -> Result<(), Refusal> {
    let mut draw = SpriteDraw::default();
    draw.place(art, origin);
    draw.pieces.retain_mut(|piece| {
        piece.look.palette |= palette;
        (0..224).contains(&piece.at.y)
    });
    batch.draw_sprites(Placing::Wrapping, &draw)
}

/// Why a part of Ridley's picture can't be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartFault {
    /// The part's map has no imported art.
    MissingArt,
    /// The sprite budget can't place the part.
    Sprites(Refusal),
}

/// Append the tail's visible links, starting at its tip.
///
/// # Errors
/// [`PartFault::MissingArt`] when `orientation` has no imported tip map, and
/// [`PartFault::Sprites`] when the sprite budget can't place a link.
pub fn tail(
    batch: &mut NmiBatch,
    art: &Art,
    orientation: usize,
    tip_first: [Pair<Px>; 7],
    camera: Position,
    palette: u8,
) -> Result<(), PartFault> {
    let tip = art.tip.get(orientation).ok_or(PartFault::MissingArt)?;
    let [base, middle, outer] = &art.links;
    for (position, map) in tip_first
        .into_iter()
        .zip([tip, outer, outer, middle, middle, base, base])
    {
        append_visible(batch, map, relative(position, camera), palette)
            .map_err(PartFault::Sprites)?;
    }
    Ok(())
}

/// Append the wings at their pre-hop draw anchor.
///
/// # Errors
/// [`PartFault::MissingArt`] when `beat` has no imported wing map, and [`PartFault::Sprites`]
/// when the sprite budget can't place it.
pub fn wings(
    batch: &mut NmiBatch,
    art: &Art,
    side: Side,
    beat: usize,
    origin: ScreenPoint,
    palette: u8,
) -> Result<(), PartFault> {
    let [left, right] = &art.wings;
    let maps = match side {
        Side::Left => left,
        Side::Right => right,
    };
    let map = maps.get(beat).ok_or(PartFault::MissingArt)?;
    append_visible(batch, map, origin, palette).map_err(PartFault::Sprites)
}

/// Append the baby's current ordinary sprite map.
///
/// # Errors
/// [`Refusal`] when the sprite budget can't place the map.
pub fn baby(
    batch: &mut NmiBatch,
    art: &Art,
    drawn: Drawn<BabyLook>,
    camera: Position,
) -> Result<(), Refusal> {
    let [first, second, third] = &art.baby;
    let art = match drawn.look {
        BabyLook::First => first,
        BabyLook::Second => second,
        BabyLook::Third => third,
    };
    append_visible(batch, art, relative(drawn.position, camera), 0)
}

/// Append the four ordered maps of the current ordinary body.
///
/// # Errors
/// [`Refusal`] when the sprite budget can't place the maps.
pub fn body(
    batch: &mut NmiBatch,
    looks: &BodyLooks,
    look: RidleyLook,
    origin: ScreenPoint,
    palette: u8,
) -> Result<(), Refusal> {
    let maps = match look {
        RidleyLook::Rest => &looks.rest,
        RidleyLook::Open => &looks.open,
        RidleyLook::Wide => &looks.wide,
        RidleyLook::TakeOff1 => &looks.takeoff1,
        RidleyLook::TakeOff2 => &looks.takeoff2,
    };
    extended_sprite::append(batch, maps, origin, palette, 0)
}
