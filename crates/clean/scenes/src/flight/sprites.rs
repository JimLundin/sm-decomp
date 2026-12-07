use core::num::Wrapping;

use crate::flight::state::{DriftingSprite, FlightSprites, SpriteWrap, VortexProgram};
use types::program::{self, Cursor};
use types::{Fixed, Pair, Parts, fixed};

use crate::flight::shows::FlightShowOwner;

const STAR_SPEED_RISE: i16 = 128;
const SPEED_TO_FRACTION: i32 = 256;
const WRAP_WIDTH: u16 = 512;

pub fn rush(sprites: &mut FlightSprites, scroll: &mut Pair<Fixed>) {
    let Some(stars) = sprites.rushing_stars.as_mut() else {
        return;
    };
    stars.speed.0 = stars.speed.0.wrapping_add(STAR_SPEED_RISE);
    let step: Fixed = Wrapping(
        i32::from(stars.speed.0)
            .wrapping_mul(SPEED_TO_FRACTION)
            .cast_unsigned(),
    );
    for place in [&mut stars.place, scroll] {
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

pub fn advance_vortex(sprites: &mut FlightSprites, program: &VortexProgram) {
    if let Some(vortex) = sprites.vortex.as_mut()
        && let Some(cursor) = vortex.cursor
    {
        vortex.cursor = vortex_turn(cursor, program);
    }
}

pub fn vortex_turn(cursor: Cursor, program: &VortexProgram) -> Option<Cursor> {
    program::run(cursor, program, &mut FlightShowOwner).after
}
