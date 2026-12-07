use core::num::Wrapping;
use core::ops::Range;

use enum_map::EnumMap;
use types::{Fixed, Pair, Parts, Px, Side, px};

use crate::flashback::clip;
use crate::flashback::ranks;
use crate::flashback::state::{
    ClipProgress, DrawRank, EncounterState, HoldBeats, PairSchedule, Ring, RingPair, RingPath,
    RingStep,
};

const FIRST_PAIR_WAIT_BEATS: u16 = 74;
const SECOND_PAIR_WAIT_BEATS: u16 = 128;
const RING_IMAGE_HOLD_BEATS: u16 = 10;

pub const FIRST_PAIR_DUE: PairSchedule = PairSchedule {
    pair: RingPair::First,
    hold: HoldBeats::of::<FIRST_PAIR_WAIT_BEATS>(),
};

const SECOND_PAIR_DUE: PairSchedule = PairSchedule {
    pair: RingPair::Second,
    hold: HoldBeats::of::<SECOND_PAIR_WAIT_BEATS>(),
};

const RING_IMAGE_HOLD: HoldBeats = HoldBeats::of::<RING_IMAGE_HOLD_BEATS>();

const RING_REACH: i32 = 8;
const SAMUS_EDGE: i32 = 5;
const RING_ROWS_TOP: u16 = 16;
const RING_ROWS_END: u16 = 208;
const RING_ROWS: Range<u16> = RING_ROWS_TOP..RING_ROWS_END;
const HIT_TIMER_BEATS: u8 = 11;

const FORWARD_HALF: Fixed = Wrapping(0x0000_8000);
const BACK_HALF: Fixed = Wrapping(0xFFFF_8000);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RingEnd {
    MeetsSamus,
    LeavesRows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RingStart {
    spawn: Pair<Px>,
    travel: Pair<Fixed>,
    end: RingEnd,
}

const fn ring_start(path: RingPath) -> RingStart {
    match path {
        RingPath::FirstToward => RingStart {
            spawn: Pair {
                x: Wrapping(112),
                y: Wrapping(72),
            },
            travel: Pair {
                x: FORWARD_HALF,
                y: FORWARD_HALF,
            },
            end: RingEnd::MeetsSamus,
        },
        RingPath::FirstAcross => RingStart {
            spawn: Pair {
                x: Wrapping(192),
                y: Wrapping(56),
            },
            travel: Pair {
                x: BACK_HALF,
                y: FORWARD_HALF,
            },
            end: RingEnd::LeavesRows,
        },
        RingPath::SecondToward => RingStart {
            spawn: Pair {
                x: Wrapping(128),
                y: Wrapping(48),
            },
            travel: Pair {
                x: FORWARD_HALF,
                y: FORWARD_HALF,
            },
            end: RingEnd::LeavesRows,
        },
        RingPath::SecondAcross => RingStart {
            spawn: Pair {
                x: Wrapping(232),
                y: Wrapping(80),
            },
            travel: Pair {
                x: BACK_HALF,
                y: FORWARD_HALF,
            },
            end: RingEnd::LeavesRows,
        },
    }
}

const fn pair_paths(pair: RingPair) -> [RingPath; 2] {
    match pair {
        RingPair::First => [RingPath::FirstToward, RingPath::FirstAcross],
        RingPair::Second => [RingPath::SecondToward, RingPath::SecondAcross],
    }
}

const fn after(pair: RingPair) -> Option<PairSchedule> {
    match pair {
        RingPair::First => Some(SECOND_PAIR_DUE),
        RingPair::Second => None,
    }
}

const fn next_ring_step(step: RingStep) -> RingStep {
    match step {
        RingStep::FormingFirst => RingStep::FormingSecond,
        RingStep::FormingSecond => RingStep::FormingThird,
        RingStep::FormingThird | RingStep::MovingFourth => RingStep::MovingFirst,
        RingStep::MovingFirst => RingStep::MovingSecond,
        RingStep::MovingSecond => RingStep::MovingThird,
        RingStep::MovingThird => RingStep::MovingFourth,
    }
}

const fn moving(step: RingStep) -> bool {
    matches!(
        step,
        RingStep::MovingFirst
            | RingStep::MovingSecond
            | RingStep::MovingThird
            | RingStep::MovingFourth
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingKnockback {
    pub direction: Side,
    pub invincible_beats: u8,
    pub knockback_beats: u8,
}

const RING_KNOCKBACK: RingKnockback = RingKnockback {
    direction: Side::Right,
    invincible_beats: HIT_TIMER_BEATS,
    knockback_beats: HIT_TIMER_BEATS,
};

enum RingFate {
    Stays(Ring),
    Leaves,
    MeetsSamus,
}

pub fn advance(
    state: &mut EncounterState,
    shaking_at_start: bool,
    samus_x: Px,
) -> Option<RingKnockback> {
    let arrivals = arrivals(state);
    let knockback = sweep(&mut state.rings, shaking_at_start, samus_x);
    for (path, ring) in arrivals {
        state.rings[path] = Some(ring);
    }
    knockback
}

fn arrivals(state: &mut EncounterState) -> Vec<(RingPath, Ring)> {
    let Some(schedule) = state.next_pair else {
        return Vec::new();
    };
    if let Some(hold) = schedule.hold.counted_down() {
        state.next_pair = Some(PairSchedule { hold, ..schedule });
        return Vec::new();
    }
    let mut taken = ranks::taken(state);
    let arrivals = pair_paths(schedule.pair)
        .into_iter()
        .map(|path| (path, spawned(path, ranks::claim(&mut taken))))
        .collect();
    state.next_pair = after(schedule.pair);
    arrivals
}

fn spawned(path: RingPath, rank: DrawRank) -> Ring {
    let spawn = ring_start(path).spawn;
    Ring {
        position: Pair {
            x: px(spawn.x),
            y: px(spawn.y),
        },
        clip: ClipProgress {
            step: RingStep::FormingFirst,
            hold: RING_IMAGE_HOLD,
        },
        rank,
    }
}

fn sweep(
    rings: &mut EnumMap<RingPath, Option<Ring>>,
    shaking_at_start: bool,
    samus_x: Px,
) -> Option<RingKnockback> {
    let mut knockback = None;
    for (path, slot) in rings.iter_mut() {
        let Some(ring) = *slot else {
            continue;
        };
        *slot = match fate(path, ring, shaking_at_start, samus_x) {
            RingFate::Stays(ring) => Some(ring),
            RingFate::Leaves => None,
            RingFate::MeetsSamus => {
                knockback = Some(RING_KNOCKBACK);
                None
            }
        };
    }
    knockback
}

fn fate(path: RingPath, ring: Ring, shaking_at_start: bool, samus_x: Px) -> RingFate {
    let clip = clip::advanced(ring.clip, |step| ClipProgress {
        step: next_ring_step(step),
        hold: RING_IMAGE_HOLD,
    });
    if !moving(ring.clip.step) {
        return RingFate::Stays(Ring { clip, ..ring });
    }
    let start = ring_start(path);
    let position = Pair {
        x: ring.position.x + start.travel.x,
        y: ring.position.y + start.travel.y,
    };
    let stays_in_play = match start.end {
        RingEnd::MeetsSamus => {
            if reaches(position.x.pixel(), samus_x) {
                return RingFate::MeetsSamus;
            }
            true
        }
        RingEnd::LeavesRows => RING_ROWS.contains(&position.y.pixel().0),
    };
    if stays_in_play && !shaking_at_start {
        RingFate::Stays(Ring {
            position,
            clip,
            rank: ring.rank,
        })
    } else {
        RingFate::Leaves
    }
}

fn reaches(ring_x: Px, samus_x: Px) -> bool {
    i32::from(ring_x.0).saturating_add(RING_REACH)
        >= i32::from(samus_x.0).saturating_sub(SAMUS_EDGE)
}
