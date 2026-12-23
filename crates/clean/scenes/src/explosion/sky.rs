use core::num;

use crate::explosion::state::{
    AsteroidField, BackdropFrame, ExplosionState, PictureAge, SkyContent,
};
use enum_map::EnumMap;
use render::plane::fixed_at;
use types::Fixed;

const SKY_WIDTH: i16 = 512;
const BACKDROP_DRAWINGS: u32 = 2;

pub(super) fn starting_asteroids(sky: &SkyContent) -> EnumMap<AsteroidField, Fixed> {
    EnumMap::from_fn(|field| {
        let asteroid = &sky.asteroids[field];
        advanced_x(fixed_at(asteroid.start.x), asteroid.speed)
    })
}

pub(crate) fn advance(state: &mut ExplosionState, sky: &SkyContent) {
    state.age = PictureAge(state.age.0.saturating_add(1));
    for (field, x) in &mut state.asteroids {
        *x = advanced_x(*x, sky.asteroids[field].speed);
    }
}

fn advanced_x(x: Fixed, speed: Fixed) -> Fixed {
    let num::Wrapping(width) = fixed_at(SKY_WIDTH);
    let num::Wrapping(advanced) = x + speed;
    num::Wrapping(
        advanced
            .cast_signed()
            .rem_euclid(width.cast_signed())
            .cast_unsigned(),
    )
}

#[must_use]
pub const fn backdrop_frame(age: PictureAge) -> BackdropFrame {
    if age.0.is_multiple_of(BACKDROP_DRAWINGS) {
        BackdropFrame::First
    } else {
        BackdropFrame::Second
    }
}
