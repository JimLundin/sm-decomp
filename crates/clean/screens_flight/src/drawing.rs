//! The sprites drawn each frame: which are left out, their order front first, where each of
//! their pieces lands on the screen, and the draws handed to the budget of pieces.

use core::ops::RangeInclusive;

use types::Pair;
use types::flight::{
    Drifter, FlightSprite, FlightSprites, Look, PieceOffset, Place, SpriteLooks, VortexLook,
    WholePlace, whole_pixels,
};
use types::sprite_budget::{Draw, Pieces};

/// Spec: `OutOfRangeSpritesAreLeftOut`. A sprite is drawn only while its whole-pixel y is
/// within these rows.
const ROWS_DRAWN: RangeInclusive<i16> = -128..=382;
/// Spec: `PiecesArePlaced`. A piece shows where it lands within these rows.
const ROWS_SHOWN: RangeInclusive<i16> = -32..=223;
/// Spec: `PiecesArePlaced`. A sprite this low has its farthest-down pieces shown at the top.
const LOW_SPRITE_ROWS: RangeInclusive<i16> = 256..=382;
/// Spec: `PiecesArePlaced`. A low sprite's piece landing on this row or below shows at the top.
const FARTHEST_DOWN_ROW: i16 = 480;
/// Spec: `PiecesArePlaced`. How far up a low sprite's farthest-down piece shows.
const ROWS_WRAPPED: i16 = 512;
/// Spec: `PiecesArePlaced`. A piece's x is taken modulo the width across.
const WIDTH_ACROSS: i16 = 512;

/// Spec: `SpritesDrawFrontToBack`. The order the sprites are drawn in, nearest first: an
/// earlier sprite shows in front, and a later one loses its pieces first when the screen runs
/// out of them.
pub const DRAW_ORDER: [FlightSprite; 6] = [
    FlightSprite::RushingStars,
    FlightSprite::Drifting(Drifter::LargeAsteroids),
    FlightSprite::Drifting(Drifter::Station),
    FlightSprite::Drifting(Drifter::SmallAsteroids),
    FlightSprite::Vortex,
    FlightSprite::Drifting(Drifter::DistantStars),
];

/// Which sprite is drawn, and so which look it shows: the vortex with the one it shows now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    /// The rushing stars, in their look.
    RushingStars,
    /// A drifting sprite with one look, in it.
    Drifting(Drifter),
    /// The vortex, in this of its two looks.
    Vortex(VortexLook),
}

/// Where a piece of a drawn sprite lands on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// It shows at this place: x 0 to 511, y −32 to 223, whole px.
    Shown(WholePlace),
    /// It lands outside the screen's rows and shows nowhere, yet still counts as a piece.
    Hidden,
}

/// A sprite drawn this frame, as the sprite drawing is told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnSprite {
    /// Which sprite, in which look.
    pub appearance: Appearance,
    /// Its whole-pixel place.
    pub place: WholePlace,
    /// Where each piece of its look lands, in the look's order.
    pub pieces: Vec<Landing>,
}

/// Spec: `SpritesDrawFrontToBack`, `OutOfRangeSpritesAreLeftOut`. The sprites placed and in
/// range, front first, each at its whole-pixel place with its pieces placed.
#[must_use]
pub fn drawn(sprites: &FlightSprites, looks: &SpriteLooks) -> Vec<DrawnSprite> {
    DRAW_ORDER
        .into_iter()
        .filter_map(|kind| placed(sprites, kind))
        .map(|(appearance, place)| (appearance, whole_pixels(place)))
        .filter(|(_, place)| ROWS_DRAWN.contains(&place.y))
        .map(|(appearance, place)| DrawnSprite {
            appearance,
            place,
            pieces: look(looks, appearance)
                .0
                .iter()
                .map(|&offset| land(place, offset))
                .collect(),
        })
        .collect()
}

/// The sprite of this kind, if placed: how it appears and where it is.
fn placed(sprites: &FlightSprites, kind: FlightSprite) -> Option<(Appearance, Place)> {
    match kind {
        FlightSprite::RushingStars => sprites
            .rushing_stars
            .map(|stars| (Appearance::RushingStars, stars.place)),
        FlightSprite::Drifting(drifter) => {
            sprites.drifting[drifter].map(|sprite| (Appearance::Drifting(drifter), sprite.place))
        }
        FlightSprite::Vortex => sprites
            .vortex
            .map(|vortex| (Appearance::Vortex(vortex.look), vortex.motion.place)),
    }
}

/// The look a sprite shows, as the scene gives it.
fn look(looks: &SpriteLooks, appearance: Appearance) -> &Look {
    match appearance {
        Appearance::RushingStars => &looks.rushing_stars,
        Appearance::Drifting(drifter) => &looks.drifting[drifter],
        Appearance::Vortex(look) => &looks.vortex[look],
    }
}

/// Spec: `PiecesArePlaced`. A piece lands at its sprite's place moved by its offset, its x
/// taken modulo 512 (x never hides it); it shows while its row is on the screen, and is hidden
/// elsewhere.
fn land(sprite: WholePlace, offset: PieceOffset) -> Landing {
    let x = sprite.x.wrapping_add(offset.x()).rem_euclid(WIDTH_ACROSS);
    let y = sprite.y.wrapping_add(i16::from(offset.y()));
    if ROWS_SHOWN.contains(&y) {
        return Landing::Shown(Pair { x, y });
    }
    low_piece_at_top(sprite.y, y).map_or(Landing::Hidden, |y| Landing::Shown(Pair { x, y }))
}

/// Spec: `PiecesArePlaced`. A sprite from row 256 to 382 whose piece lands on row 480 or
/// below shows that piece 512 rows higher, along the screen's upper border.
fn low_piece_at_top(sprite_y: i16, y: i16) -> Option<i16> {
    (LOW_SPRITE_ROWS.contains(&sprite_y) && y >= FARTHEST_DOWN_ROW)
        .then(|| y.wrapping_sub(ROWS_WRAPPED))
}

/// Spec: `SpritesDrawFrontToBack`. One capped draw to the budget for each sprite drawn whose
/// look has pieces, in the drawn order, its count every piece of its look, hidden ones
/// included.
#[must_use]
pub fn budget_draws(drawn: &[DrawnSprite]) -> Vec<Draw> {
    drawn
        .iter()
        .filter(|sprite| !sprite.pieces.is_empty())
        .map(|sprite| {
            Draw::Capped(Pieces(
                u16::try_from(sprite.pieces.len()).unwrap_or(u16::MAX),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::DRAW_ORDER;

    #[test]
    fn the_order_names_each_kind_once() {
        for (index, kind) in DRAW_ORDER.iter().enumerate() {
            assert!(!DRAW_ORDER[..index].contains(kind), "{kind:?} twice");
        }
    }
}
