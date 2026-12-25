use core::num;
use core::num::Wrapping;

use enum_map::{EnumMap, enum_map};
use types::program::Frames;
use types::{Px, Radius};

use crate::bosses::ridley::wait::WakeWait;
use crate::door::kind::{DoorKind, REFERENCE_DOOR_RADIUS};
use crate::population::stage::Shake;
use crate::shaft::pad::wait::PadWait;

const REACH: u16 = 48;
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
    pub poll: Option<Frames>,
    pub hold: Option<Frames>,
    pub strong_below: u16,
    pub small: Shake,
    pub strong: Shake,
    pub pad_wait: PadWait,
    pub floor: Px,
    pub rhythm: num::NonZeroU16,
    pub slam: Option<Frames>,
    pub wake: WakeWait,
    pub pace: num::NonZeroU8,
    pub tail_reach: u8,
    pub steam_rest: num::NonZeroU8,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            reach: REACH,
            door_radii: enum_map! {
                DoorKind::Door => REFERENCE_DOOR_RADIUS,
                DoorKind::GetawayWall => REFERENCE_DOOR_RADIUS,
                DoorKind::RidleyDoor => REFERENCE_DOOR_RADIUS,
                DoorKind::ShaftDoor => REFERENCE_DOOR_RADIUS,
            },
            poll: None,
            hold: None,
            strong_below: STRONG_BELOW,
            small: SMALL,
            strong: STRONG,
            pad_wait: PAD_WAIT,
            floor: FLOOR,
            rhythm: RHYTHM,
            slam: None,
            wake: WAKE,
            pace: PACE,
            tail_reach: TAIL_REACH,
            steam_rest: STEAM_REST,
        }
    }
}
