use core::num;

use crate::explosion::state::{
    AsteroidContent, AsteroidField, BackdropFrame, ExplosionState, PictureAge, SkyContent,
};
use enum_map::EnumMap;
use render::plane::fixed_at;
use types::Fixed;

const SKY_WIDTH: i16 = 512;
const BACKDROP_DRAWINGS: u32 = 2;

pub(super) fn starting_asteroids(sky: &SkyContent) -> EnumMap<AsteroidField, Fixed> {
    EnumMap::from_array(sky.asteroids.as_array().each_ref().map(starting_x))
}

fn starting_x(asteroid: &AsteroidContent) -> Fixed {
    advanced_x(fixed_at(asteroid.start.x), asteroid.speed)
}

impl PictureAge {
    const fn advanced(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    const fn is_first_backdrop(self) -> bool {
        self.0.is_multiple_of(BACKDROP_DRAWINGS)
    }
}

impl ExplosionState {
    pub(crate) fn advance_sky(&mut self, sky: &SkyContent) {
        self.age = self.age.advanced();
        self.asteroids = self
            .asteroids
            .map(|field, x| advanced_x(x, sky.asteroids[field].speed));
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
    if age.is_first_backdrop() {
        BackdropFrame::First
    } else {
        BackdropFrame::Second
    }
}
