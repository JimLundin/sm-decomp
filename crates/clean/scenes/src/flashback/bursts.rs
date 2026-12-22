use core::num;
use types::program::clip::{self as picture_clip, START};
use types::program::{At, Cursor, Frames};

use enum_map::EnumMap;
use types::Pair;

use crate::clip;
use crate::flashback::brain::BRAIN_ORIGIN;
use crate::flashback::content::{BurstSize, EncounterContent};
use crate::flashback::ranks;
use crate::flashback::state::{BurstPlace, EncounterState, FlashbackBurst};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BurstStart {
    size: BurstSize,
    offset: Pair<i16>,
    delay: Frames,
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

const fn burst_start(place: BurstPlace) -> BurstStart {
    match place {
        BurstPlace::Near => BurstStart {
            size: BurstSize::Small,
            offset: NEAR,
            delay: Frames::of::<NEAR_DELAY_BEATS>(),
        },
        BurstPlace::Low => BurstStart {
            size: BurstSize::Small,
            offset: LOW,
            delay: Frames::of::<LOW_DELAY_BEATS>(),
        },
        BurstPlace::High => BurstStart {
            size: BurstSize::Small,
            offset: HIGH,
            delay: Frames::of::<HIGH_DELAY_BEATS>(),
        },
        BurstPlace::Centre => BurstStart {
            size: BurstSize::Large,
            offset: CENTRE,
            delay: Frames::of::<CENTRE_DELAY_BEATS>(),
        },
        BurstPlace::UpperRight => BurstStart {
            size: BurstSize::Large,
            offset: UPPER_RIGHT,
            delay: Frames::of::<UPPER_RIGHT_DELAY_BEATS>(),
        },
        BurstPlace::LowerLeft => BurstStart {
            size: BurstSize::Large,
            offset: LOWER_LEFT,
            delay: Frames::of::<LOWER_LEFT_DELAY_BEATS>(),
        },
        BurstPlace::UpperLeft => BurstStart {
            size: BurstSize::Large,
            offset: UPPER_LEFT,
            delay: Frames::of::<UPPER_LEFT_DELAY_BEATS>(),
        },
        BurstPlace::LowerRight => BurstStart {
            size: BurstSize::Large,
            offset: LOWER_RIGHT,
            delay: Frames::of::<LOWER_RIGHT_DELAY_BEATS>(),
        },
    }
}

pub(crate) const fn size(place: BurstPlace) -> BurstSize {
    burst_start(place).size
}

pub(crate) fn admits(place: BurstPlace, cursor: Cursor, content: &EncounterContent) -> bool {
    let start = burst_start(place);
    match cursor.at {
        At::Before(_) => {
            cursor.at == START.at && cursor.counter.is_none() && cursor.hold <= start.delay
        }
        At::On(_) => picture_clip::admits(cursor, content.burst(start.size)),
    }
}

pub(crate) fn pulse(
    bursts: &mut EnumMap<BurstPlace, Option<FlashbackBurst>>,
    content: &EncounterContent,
) {
    for (place, slot) in bursts.iter_mut() {
        if let Some(burst) = slot {
            burst.clip = clip::advanced(burst.clip, content.burst(size(place)));
        }
    }
}

const BURST_ORDER: [BurstPlace; 8] = [
    BurstPlace::Near,
    BurstPlace::Low,
    BurstPlace::High,
    BurstPlace::Centre,
    BurstPlace::UpperRight,
    BurstPlace::LowerLeft,
    BurstPlace::UpperLeft,
    BurstPlace::LowerRight,
];

pub(crate) fn reserve(state: &mut EncounterState) {
    let mut taken = ranks::taken(state);
    for place in BURST_ORDER {
        let start = burst_start(place);
        state.bursts[place] = Some(FlashbackBurst {
            at: Pair {
                x: BRAIN_ORIGIN.x + num::Wrapping(start.offset.x.cast_unsigned()),
                y: BRAIN_ORIGIN.y + num::Wrapping(start.offset.y.cast_unsigned()),
            },
            clip: Cursor {
                hold: start.delay,
                ..START
            },
            rank: ranks::claim(&mut taken),
        });
    }
}
