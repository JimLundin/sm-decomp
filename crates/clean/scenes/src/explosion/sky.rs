use core::num;

use crate::explosion::state::{BackdropFrame, ExplosionState, PictureAge, SkyContent};
use enum_map::EnumMap;
use render::plane::fixed_at;

const SKY_WIDTH: i16 = 512;
const BACKDROP_DRAWINGS: u32 = 2;

pub(crate) fn place(state: &mut ExplosionState, sky: &SkyContent) {
    state.age = PictureAge(0);
    state.asteroids = EnumMap::from_fn(|field| fixed_at(sky.asteroids[field].start.x));
    state.bursts.clear();
    advance(state, sky);
}

pub(crate) fn advance(state: &mut ExplosionState, sky: &SkyContent) {
    state.age = PictureAge(state.age.0.saturating_add(1));
    let width = fixed_at(SKY_WIDTH).0.cast_signed();
    for (field, x) in &mut state.asteroids {
        *x += sky.asteroids[field].speed;
        *x = num::Wrapping(x.0.cast_signed().rem_euclid(width).cast_unsigned());
    }
}

#[must_use]
pub const fn backdrop_frame(age: PictureAge) -> BackdropFrame {
    if age.0.is_multiple_of(BACKDROP_DRAWINGS) {
        BackdropFrame::First
    } else {
        BackdropFrame::Second
    }
}
