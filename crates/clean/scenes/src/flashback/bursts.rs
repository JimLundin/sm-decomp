use core::num;

use enum_map::EnumMap;
use types::Pair;

use crate::flashback::brain::BRAIN_ORIGIN;
use crate::flashback::clip;
use crate::flashback::ranks;
use crate::flashback::state::{
    BurstPlace, BurstStep, ClipProgress, EncounterState, FlashbackBurst, HoldBeats,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurstSize {
    Small,
    Large,
}

impl BurstSize {
    pub(crate) const fn at(place: BurstPlace) -> Self {
        burst_start(place).size
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BurstStart {
    size: BurstSize,
    offset: Pair<i16>,
    delay: HoldBeats,
}

const NEAR_DELAY_BEATS: u16 = 1;
const LOW_DELAY_BEATS: u16 = 8;
const HIGH_DELAY_BEATS: u16 = 16;
const CENTRE_DELAY_BEATS: u16 = 1;
const UPPER_RIGHT_DELAY_BEATS: u16 = 16;
const LOWER_LEFT_DELAY_BEATS: u16 = 32;
const UPPER_LEFT_DELAY_BEATS: u16 = 48;
const LOWER_RIGHT_DELAY_BEATS: u16 = 64;

const NEAR: Pair<i16> = Pair { x: 16, y: 0 };
const LOW: Pair<i16> = Pair { x: -16, y: 4 };
const HIGH: Pair<i16> = Pair { x: -16, y: -8 };
const CENTRE: Pair<i16> = Pair { x: 0, y: 0 };
const UPPER_RIGHT: Pair<i16> = Pair { x: 16, y: -16 };
const LOWER_LEFT: Pair<i16> = Pair { x: -16, y: 8 };
const UPPER_LEFT: Pair<i16> = Pair { x: -8, y: -16 };
const LOWER_RIGHT: Pair<i16> = Pair { x: 8, y: 8 };

const SMALL_IMAGE_HOLD_BEATS: u16 = 3;
const LARGE_IMAGE_HOLD_BEATS: u16 = 6;
const BLANK_HOLD_BEATS: u16 = 16;

const fn burst_start(place: BurstPlace) -> BurstStart {
    match place {
        BurstPlace::Near => BurstStart {
            size: BurstSize::Small,
            offset: NEAR,
            delay: HoldBeats::of::<NEAR_DELAY_BEATS>(),
        },
        BurstPlace::Low => BurstStart {
            size: BurstSize::Small,
            offset: LOW,
            delay: HoldBeats::of::<LOW_DELAY_BEATS>(),
        },
        BurstPlace::High => BurstStart {
            size: BurstSize::Small,
            offset: HIGH,
            delay: HoldBeats::of::<HIGH_DELAY_BEATS>(),
        },
        BurstPlace::Centre => BurstStart {
            size: BurstSize::Large,
            offset: CENTRE,
            delay: HoldBeats::of::<CENTRE_DELAY_BEATS>(),
        },
        BurstPlace::UpperRight => BurstStart {
            size: BurstSize::Large,
            offset: UPPER_RIGHT,
            delay: HoldBeats::of::<UPPER_RIGHT_DELAY_BEATS>(),
        },
        BurstPlace::LowerLeft => BurstStart {
            size: BurstSize::Large,
            offset: LOWER_LEFT,
            delay: HoldBeats::of::<LOWER_LEFT_DELAY_BEATS>(),
        },
        BurstPlace::UpperLeft => BurstStart {
            size: BurstSize::Large,
            offset: UPPER_LEFT,
            delay: HoldBeats::of::<UPPER_LEFT_DELAY_BEATS>(),
        },
        BurstPlace::LowerRight => BurstStart {
            size: BurstSize::Large,
            offset: LOWER_RIGHT,
            delay: HoldBeats::of::<LOWER_RIGHT_DELAY_BEATS>(),
        },
    }
}

const fn image_hold(size: BurstSize) -> HoldBeats {
    match size {
        BurstSize::Small => HoldBeats::of::<SMALL_IMAGE_HOLD_BEATS>(),
        BurstSize::Large => HoldBeats::of::<LARGE_IMAGE_HOLD_BEATS>(),
    }
}

const BLANK_HOLD: HoldBeats = HoldBeats::of::<BLANK_HOLD_BEATS>();

const fn next_burst_step(step: BurstStep) -> BurstStep {
    match step {
        BurstStep::Waiting | BurstStep::Blank => BurstStep::First,
        BurstStep::First => BurstStep::Second,
        BurstStep::Second => BurstStep::Third,
        BurstStep::Third => BurstStep::Fourth,
        BurstStep::Fourth => BurstStep::Fifth,
        BurstStep::Fifth => BurstStep::Sixth,
        BurstStep::Sixth => BurstStep::Blank,
    }
}

fn burst_after(step: BurstStep, size: BurstSize) -> ClipProgress<BurstStep> {
    let next = next_burst_step(step);
    let hold = if next == BurstStep::Blank {
        BLANK_HOLD
    } else {
        image_hold(size)
    };
    ClipProgress { step: next, hold }
}

pub fn pulse(bursts: &mut EnumMap<BurstPlace, Option<FlashbackBurst>>) {
    for (place, slot) in bursts.iter_mut() {
        if let Some(burst) = slot {
            let size = BurstSize::at(place);
            burst.clip = clip::advanced(burst.clip, |step| burst_after(step, size));
        }
    }
}

pub fn reserve(state: &mut EncounterState) {
    let mut taken = ranks::taken(state);
    for (place, slot) in &mut state.bursts {
        let start = burst_start(place);
        *slot = Some(FlashbackBurst {
            at: Pair {
                x: BRAIN_ORIGIN.x + num::Wrapping(start.offset.x.cast_unsigned()),
                y: BRAIN_ORIGIN.y + num::Wrapping(start.offset.y.cast_unsigned()),
            },
            clip: ClipProgress {
                step: BurstStep::Waiting,
                hold: start.delay,
            },
            rank: ranks::claim(&mut taken),
        });
    }
}
