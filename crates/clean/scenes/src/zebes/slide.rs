use core::num;

use types::zebes::ZebesScene;

use crate::zebes::state::{PictureMotion, ScenePicture, UpwardSpeed, ZebesStage, ZebesState};

const PLANET_ACCELERATION: u16 = 64;
const STAR_ACCELERATION: u16 = 32;
const POSITION_PER_SPEED: u32 = 256;
const EXIT_Y: i16 = -128;

const fn acceleration(which: ScenePicture) -> Option<u16> {
    match which {
        ScenePicture::Planet => Some(PLANET_ACCELERATION),
        ScenePicture::Stars(_) => Some(STAR_ACCELERATION),
        ScenePicture::English | ScenePicture::Japanese => None,
    }
}

fn rise(motion: PictureMotion, acceleration: u16) -> PictureMotion {
    let speed = motion.speed.0.saturating_add(acceleration);
    let rise = num::Wrapping(u32::from(speed).wrapping_mul(POSITION_PER_SPEED));
    let mut position = motion.position;
    position.y -= rise;
    PictureMotion {
        position,
        speed: UpwardSpeed(speed),
    }
}

pub fn slide(state: &mut ZebesState, scene: &ZebesScene) {
    let last_field = ScenePicture::Stars(scene.planet.last_field);
    let mut last_field_left = false;
    for (which, placed) in &mut state.pictures {
        let (Some(motion), Some(acceleration)) = (*placed, acceleration(which)) else {
            continue;
        };
        let moved = rise(motion, acceleration);
        if moved.whole_pixels().y < EXIT_Y {
            *placed = None;
            last_field_left |= which == last_field;
        } else {
            *placed = Some(moved);
        }
    }
    if last_field_left {
        state.stage = ZebesStage::Leaving;
    }
}
