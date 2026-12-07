use core::ops::RangeInclusive;

use crate::flight::state::{
    Drifter, FlightSprite, FlightSprites, Look, PieceOffset, Place, Scene, SpriteLooks, VortexLook,
    VortexProgram, WholePlace, whole_pixels,
};
use render::sprite_budget::{Draw, Pieces};
use types::Pair;

const ROWS_DRAWN: RangeInclusive<i16> = -128..=382;
const ROWS_SHOWN: RangeInclusive<i16> = -32..=223;
const LOW_SPRITE_ROWS: RangeInclusive<i16> = 256..=382;
const FARTHEST_DOWN_ROW: i16 = 480;
const ROWS_WRAPPED: i16 = 512;
const WIDTH_ACROSS: i16 = 512;

pub const DRAW_ORDER: [FlightSprite; 6] = [
    FlightSprite::RushingStars,
    FlightSprite::Drifting(Drifter::LargeAsteroids),
    FlightSprite::Drifting(Drifter::Station),
    FlightSprite::Drifting(Drifter::SmallAsteroids),
    FlightSprite::Vortex,
    FlightSprite::Drifting(Drifter::DistantStars),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    RushingStars,
    Drifting(Drifter),
    Vortex(VortexLook),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    Shown(WholePlace),
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnSprite {
    pub appearance: Appearance,
    pub place: WholePlace,
    pub pieces: Vec<Landing>,
}

#[must_use]
pub fn drawn(sprites: &FlightSprites, scene: &Scene) -> Vec<DrawnSprite> {
    DRAW_ORDER
        .into_iter()
        .filter_map(|kind| placed(sprites, &scene.vortex, kind))
        .map(|(appearance, place)| (appearance, whole_pixels(place)))
        .filter(|(_, place)| ROWS_DRAWN.contains(&place.y))
        .map(|(appearance, place)| DrawnSprite {
            appearance,
            place,
            pieces: look(&scene.looks, appearance)
                .0
                .iter()
                .map(|&offset| land(place, offset))
                .collect(),
        })
        .collect()
}

fn placed(
    sprites: &FlightSprites,
    program: &VortexProgram,
    kind: FlightSprite,
) -> Option<(Appearance, Place)> {
    match kind {
        FlightSprite::RushingStars => sprites
            .rushing_stars
            .map(|stars| (Appearance::RushingStars, stars.place)),
        FlightSprite::Drifting(drifter) => {
            sprites.drifting[drifter].map(|sprite| (Appearance::Drifting(drifter), sprite.place))
        }
        FlightSprite::Vortex => {
            let vortex = sprites.vortex?;
            let &look = program.showing(vortex.cursor?)?;
            Some((Appearance::Vortex(look), vortex.motion.place))
        }
    }
}

fn look(looks: &SpriteLooks, appearance: Appearance) -> &Look {
    match appearance {
        Appearance::RushingStars => &looks.rushing_stars,
        Appearance::Drifting(drifter) => &looks.drifting[drifter],
        Appearance::Vortex(look) => &looks.vortex[look],
    }
}

fn land(sprite: WholePlace, offset: PieceOffset) -> Landing {
    let x = sprite.x.wrapping_add(offset.x()).rem_euclid(WIDTH_ACROSS);
    let y = sprite.y.wrapping_add(i16::from(offset.y()));
    if ROWS_SHOWN.contains(&y) {
        return Landing::Shown(Pair { x, y });
    }
    low_piece_at_top(sprite.y, y).map_or(Landing::Hidden, |y| Landing::Shown(Pair { x, y }))
}

fn low_piece_at_top(sprite_y: i16, y: i16) -> Option<i16> {
    (LOW_SPRITE_ROWS.contains(&sprite_y) && y >= FARTHEST_DOWN_ROW)
        .then(|| y.wrapping_sub(ROWS_WRAPPED))
}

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
mod tests;
