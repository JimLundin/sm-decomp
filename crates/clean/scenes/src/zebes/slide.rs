use core::num;

use crate::zebes::content::ZebesScene;
use types::Pair;

use crate::zebes::state::{PictureMotion, UpwardSpeed, ZebesPicture, ZebesStage, ZebesState};

const PLANET_ACCELERATION: u16 = 64;
const STAR_ACCELERATION: u16 = 32;
const POSITION_PER_SPEED: u32 = 256;
const EXIT_Y: i16 = -128;

const fn acceleration(which: ZebesPicture) -> Option<u16> {
    match which {
        ZebesPicture::Planet => Some(PLANET_ACCELERATION),
        ZebesPicture::Stars(_) => Some(STAR_ACCELERATION),
        ZebesPicture::English | ZebesPicture::Japanese => None,
    }
}

fn rise(motion: PictureMotion, acceleration: u16) -> PictureMotion {
    let UpwardSpeed(previous) = motion.speed;
    let speed = previous.saturating_add(acceleration);
    let rise = num::Wrapping(u32::from(speed).wrapping_mul(POSITION_PER_SPEED));
    PictureMotion {
        position: Pair {
            x: motion.position.x,
            y: motion.position.y - rise,
        },
        speed: UpwardSpeed(speed),
    }
}

pub(crate) fn slide(state: &mut ZebesState, scene: &ZebesScene) {
    let last_field = ZebesPicture::Stars(scene.planet.last_field);
    for (which, placed) in &mut state.pictures {
        let moved = if let Some(acceleration) = acceleration(which)
            && let Some(motion) = placed.as_ref().copied()
        {
            rise(motion, acceleration)
        } else {
            continue;
        };
        *placed = if moved.whole_pixels().y >= EXIT_Y {
            Some(moved)
        } else {
            None
        };
        if placed.is_none() && which == last_field {
            state.stage = ZebesStage::Leaving;
        }
    }
}
