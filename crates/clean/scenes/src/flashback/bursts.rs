use core::num;
use types::program::clip::START;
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

const NEAR_OFFSET: Pair<i16> = Pair { x: 16, y: 0 };
const NEAR: BurstStart = BurstStart {
    size: BurstSize::Small,
    offset: NEAR_OFFSET,
    delay: Frames::ONE,
};

const LOW_OFFSET: Pair<i16> = Pair { x: -16, y: 4 };
const LOW_DELAY: u16 = 8;
const LOW: BurstStart = BurstStart {
    size: BurstSize::Small,
    offset: LOW_OFFSET,
    delay: Frames::of::<LOW_DELAY>(),
};

const HIGH_OFFSET: Pair<i16> = Pair { x: -16, y: -8 };
const HIGH_DELAY: u16 = 16;
const HIGH: BurstStart = BurstStart {
    size: BurstSize::Small,
    offset: HIGH_OFFSET,
    delay: Frames::of::<HIGH_DELAY>(),
};

const CENTRE_OFFSET: Pair<i16> = Pair { x: 0, y: 0 };
const CENTRE: BurstStart = BurstStart {
    size: BurstSize::Large,
    offset: CENTRE_OFFSET,
    delay: Frames::ONE,
};

const UPPER_RIGHT_OFFSET: Pair<i16> = Pair { x: 16, y: -16 };
const UPPER_RIGHT_DELAY: u16 = 16;
const UPPER_RIGHT: BurstStart = BurstStart {
    size: BurstSize::Large,
    offset: UPPER_RIGHT_OFFSET,
    delay: Frames::of::<UPPER_RIGHT_DELAY>(),
};

const LOWER_LEFT_OFFSET: Pair<i16> = Pair { x: -16, y: 8 };
const LOWER_LEFT_DELAY: u16 = 32;
const LOWER_LEFT: BurstStart = BurstStart {
    size: BurstSize::Large,
    offset: LOWER_LEFT_OFFSET,
    delay: Frames::of::<LOWER_LEFT_DELAY>(),
};

const UPPER_LEFT_OFFSET: Pair<i16> = Pair { x: -8, y: -16 };
const UPPER_LEFT_DELAY: u16 = 48;
const UPPER_LEFT: BurstStart = BurstStart {
    size: BurstSize::Large,
    offset: UPPER_LEFT_OFFSET,
    delay: Frames::of::<UPPER_LEFT_DELAY>(),
};

const LOWER_RIGHT_OFFSET: Pair<i16> = Pair { x: 8, y: 8 };
const LOWER_RIGHT_DELAY: u16 = 64;
const LOWER_RIGHT: BurstStart = BurstStart {
    size: BurstSize::Large,
    offset: LOWER_RIGHT_OFFSET,
    delay: Frames::of::<LOWER_RIGHT_DELAY>(),
};

const fn burst_start(place: BurstPlace) -> BurstStart {
    match place {
        BurstPlace::Near => NEAR,
        BurstPlace::Low => LOW,
        BurstPlace::High => HIGH,
        BurstPlace::Centre => CENTRE,
        BurstPlace::UpperRight => UPPER_RIGHT,
        BurstPlace::LowerLeft => LOWER_LEFT,
        BurstPlace::UpperLeft => UPPER_LEFT,
        BurstPlace::LowerRight => LOWER_RIGHT,
    }
}

pub(crate) const fn size(place: BurstPlace) -> BurstSize {
    burst_start(place).size
}

pub(crate) fn is_valid(place: BurstPlace, cursor: Cursor, content: &EncounterContent) -> bool {
    let start = burst_start(place);
    match cursor.at {
        At::Before(_) => {
            cursor.at == START.at && cursor.counter.is_none() && cursor.hold <= start.delay
        }
        At::On(_) => types::program::clip::can_admit(cursor, content.burst(start.size)),
    }
}

pub(crate) fn pulsed(
    bursts: EnumMap<BurstPlace, Option<FlashbackBurst>>,
    content: &EncounterContent,
) -> EnumMap<BurstPlace, Option<FlashbackBurst>> {
    bursts.map(|place, slot| slot.map(|burst| pulsed_burst(place, burst, content)))
}

fn pulsed_burst(
    place: BurstPlace,
    burst: FlashbackBurst,
    content: &EncounterContent,
) -> FlashbackBurst {
    FlashbackBurst {
        clip: clip::advanced(burst.clip, content.burst(size(place))),
        ..burst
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

impl EncounterState {
    pub(crate) fn reserve_bursts(&mut self) {
        let mut taken = ranks::taken(self);
        for place in BURST_ORDER {
            let start = burst_start(place);
            self.bursts[place] = Some(FlashbackBurst {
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
}
