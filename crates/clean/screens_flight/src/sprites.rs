//! The flight's sprites in motion: the stars rushing past, the sprites drifting sideways and the
//! vortex flickering between its looks.

use core::num::Wrapping;

use types::flight::{DriftingSprite, FlightSprites, Plane, SpriteWrap};
use types::{Fixed, Parts, fixed};

/// Spec: `StarsRushPast`. The rushing stars' speed rises by this each frame, in 256ths of a px
/// per frame: half a pixel.
const STAR_SPEED_RISE: i16 = 128;
/// A speed in 256ths of a px is this many 65,536ths.
const SPEED_TO_FRACTION: i32 = 256;
/// Spec: `SpritesDrift`. A wrapping sprite's whole pixels are taken modulo this.
const WRAP_WIDTH: u16 = 512;

/// Spec: `StarsRushPast`. The rushing stars' speed rises by half a pixel per frame; then the
/// stars and the plane each move by it, down and to the right alike. With no rushing stars,
/// nothing rushes.
pub fn rush(sprites: &mut FlightSprites, plane: &mut Plane) {
    let Some(stars) = sprites.rushing_stars.as_mut() else {
        return;
    };
    stars.speed.0 = stars.speed.0.wrapping_add(STAR_SPEED_RISE);
    let step: Fixed = Wrapping(
        i32::from(stars.speed.0)
            .wrapping_mul(SPEED_TO_FRACTION)
            .cast_unsigned(),
    );
    for place in [&mut stars.place, &mut plane.position] {
        place.x += step;
        place.y += step;
    }
}

/// Spec: `SpritesDrift`. Each drifting sprite, the vortex included, moves sideways by its
/// drift, whatever the stage.
pub fn drift(sprites: &mut FlightSprites) {
    let vortex = sprites.vortex.as_mut().map(|vortex| &mut vortex.motion);
    for sprite in sprites.drifting.values_mut().flatten().chain(vortex) {
        drift_one(sprite);
    }
}

/// Spec: `SpritesDrift`. A sprite moves sideways by its drift; one that wraps comes back in on
/// the other side of 512 px, one that doesn't runs on, signed 16-bit.
fn drift_one(sprite: &mut DriftingSprite) {
    let x = sprite.place.x + Wrapping(sprite.drift.0.cast_unsigned());
    sprite.place.x = match sprite.wrap {
        SpriteWrap::Wraps => fixed(Wrapping(x.pixel().0 % WRAP_WIDTH), x.sub()),
        SpriteWrap::RunsOn => x,
    };
}

/// Spec: `VortexAlternates`. A vortex placed as the frame begins shows its other look this
/// frame, whatever the stage and whether or not it is drawn.
///
/// The frame runs this before the stage's step, so a vortex the turn places this frame keeps
/// its first look (`ViewTurnsAway`); no other step of the frame reads the look.
pub const fn alternate(sprites: &mut FlightSprites) {
    if let Some(vortex) = sprites.vortex.as_mut() {
        vortex.look = vortex.look.other();
    }
}
