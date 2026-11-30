use core::num::Wrapping;

use types::flight::{DriftingSprite, FlightSprites, Plane, SpriteWrap};
use types::{Fixed, Parts, fixed};

const STAR_SPEED_RISE: i16 = 128;
const SPEED_TO_FRACTION: i32 = 256;
const WRAP_WIDTH: u16 = 512;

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

pub fn drift(sprites: &mut FlightSprites) {
    let vortex = sprites.vortex.as_mut().map(|vortex| &mut vortex.motion);
    for sprite in sprites.drifting.values_mut().flatten().chain(vortex) {
        drift_one(sprite);
    }
}

fn drift_one(sprite: &mut DriftingSprite) {
    let x = sprite.place.x + Wrapping(sprite.drift.0.cast_unsigned());
    sprite.place.x = match sprite.wrap {
        SpriteWrap::Wraps => fixed(Wrapping(x.pixel().0 % WRAP_WIDTH), x.sub()),
        SpriteWrap::RunsOn => x,
    };
}

pub const fn alternate(sprites: &mut FlightSprites) {
    if let Some(vortex) = sprites.vortex.as_mut() {
        vortex.look = vortex.look.other();
    }
}
