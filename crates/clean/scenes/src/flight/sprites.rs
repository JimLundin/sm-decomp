use core::num::Wrapping;

use crate::flight::state::{DriftingSprite, FlightSprites, SpriteWrap, VortexProgram};
use types::program::Cursor;
use types::{Fixed, Pair, Parts, fixed};

use types::program::clip;

const STAR_SPEED_RISE: i16 = 128;
const SPEED_TO_FRACTION: i32 = 256;
const DRIFT_WRAP_WIDTH: u16 = 512;

pub(crate) fn rush(sprites: &mut FlightSprites, scroll: &mut Pair<Fixed>) {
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

pub(crate) fn drift(sprites: &mut FlightSprites) {
    let vortex = sprites.vortex.as_mut().map(|vortex| &mut vortex.motion);
    for sprite in sprites.drifting.values_mut().flatten().chain(vortex) {
        drift_one(sprite);
    }
}

fn drift_one(sprite: &mut DriftingSprite) {
    let x = sprite.place.x + Wrapping(sprite.drift.0.cast_unsigned());
    sprite.place.x = match sprite.wrap {
        SpriteWrap::Wraps => wrap_drift(x),
        SpriteWrap::RunsOn => x,
    };
}

fn wrap_drift(x: Fixed) -> Fixed {
    fixed(Wrapping(x.pixel().0 % DRIFT_WRAP_WIDTH), x.sub())
}

pub(crate) fn advance_vortex(sprites: &mut FlightSprites, program: &VortexProgram) {
    if let Some(vortex) = sprites.vortex.as_mut()
        && let Some(cursor) = vortex.cursor
    {
        vortex.cursor = vortex_turn(cursor, program);
    }
}

pub(crate) fn vortex_turn(cursor: Cursor, program: &VortexProgram) -> Option<Cursor> {
    clip::run(cursor, program).after
}
