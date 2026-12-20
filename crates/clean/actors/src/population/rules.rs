use core::num;
use core::num::Wrapping;

use enum_map::{EnumMap, enum_map};
use types::{Px, Radius};

use crate::bosses::ridley::wait::WakeWait;
use crate::door::kind::{DoorKind, REFERENCE_DOOR_RADIUS};
use crate::door::phase::Wait;
use crate::population::stage::Shake;
use crate::shaft::pad::wait::PadWait;

const REACH: u16 = 48;
const POLL_FRAMES: u16 = 2;
const POLL: Wait = Wait::new(POLL_FRAMES).expect("the poll is 2 frames, not 0");
const HOLD_FRAMES: u16 = 5;
const HOLD: Wait = Wait::new(HOLD_FRAMES).expect("the hold is 5 frames, not 0");
const STRONG_BELOW: u16 = 128;
const SMALL: Shake = Shake {
    strength: 1,
    length: 2,
};
const STRONG: Shake = Shake {
    strength: 3,
    length: 4,
};
const PAD_WAIT_FRAMES: u16 = 60;
const PAD_WAIT: PadWait = PadWait::new(PAD_WAIT_FRAMES).expect("the wait is 60, within 32,768");
const FLOOR: Px = Wrapping(72);
const RHYTHM_FRAMES: u16 = 8;
const RHYTHM: num::NonZeroU16 =
    num::NonZeroU16::new(RHYTHM_FRAMES).expect("the rhythm is 8 frames, not 0");
const SLAM_FRAMES: u16 = 2;
const SLAM: Wait = Wait::new(SLAM_FRAMES).expect("the slam's hold is 2 frames, not 0");
const WAKE_FRAMES: u16 = 512;
const WAKE: WakeWait = WakeWait::new(WAKE_FRAMES).expect("the wait is 512, from 1 to 32,768");
const PACE_RUNS: u8 = 2;
const PACE: num::NonZeroU8 = num::NonZeroU8::new(PACE_RUNS).expect("the pace is 2 runs, not 0");
const TAIL_REACH: u8 = 14;
const STEAM_REST_RUNS: u8 = 64;
const STEAM_REST: num::NonZeroU8 =
    num::NonZeroU8::new(STEAM_REST_RUNS).expect("the rest is 64 runs, not 0");

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Rules {
    pub reach: u16,
    pub door_radii: EnumMap<DoorKind, Radius>,
    pub poll: Wait,
    pub hold: Wait,
    pub strong_below: u16,
    pub small: Shake,
    pub strong: Shake,
    pub pad_wait: PadWait,
    pub floor: Px,
    pub rhythm: num::NonZeroU16,
    pub slam: Wait,
    pub wake: WakeWait,
    pub pace: num::NonZeroU8,
    pub tail_reach: u8,
    pub steam_rest: num::NonZeroU8,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            reach: REACH,
            door_radii: enum_map! { _ => REFERENCE_DOOR_RADIUS },
            poll: POLL,
            hold: HOLD,
            strong_below: STRONG_BELOW,
            small: SMALL,
            strong: STRONG,
            pad_wait: PAD_WAIT,
            floor: FLOOR,
            rhythm: RHYTHM,
            slam: SLAM,
            wake: WAKE,
            pace: PACE,
            tail_reach: TAIL_REACH,
            steam_rest: STEAM_REST,
        }
    }
}
