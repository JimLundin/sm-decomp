use enum_map::EnumMap;
use types::explosion::{BackdropFrame, ExplosionState, PictureAge, SkyContent, Subpixels};

const SKY_WIDTH: Subpixels = Subpixels::whole(512);
const BACKDROP_DRAWINGS: u32 = 2;

pub fn place(state: &mut ExplosionState, sky: &SkyContent) {
    state.age = PictureAge(0);
    state.asteroids =
        EnumMap::from_fn(|field| Subpixels::whole(i32::from(sky.asteroids[field].start.x)));
    state.bursts.clear();
    advance(state, sky);
}

pub fn advance(state: &mut ExplosionState, sky: &SkyContent) {
    state.age = PictureAge(state.age.0.saturating_add(1));
    for (field, x) in &mut state.asteroids {
        *x = x.plus(sky.asteroids[field].speed).wrapped(SKY_WIDTH);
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
