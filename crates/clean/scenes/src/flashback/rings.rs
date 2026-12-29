use core::num::Wrapping;
use core::ops::Range;
use types::program::clip::{Clip, START};
use types::program::{Frames, Program};

use types::{Fixed, Pair, Parts, Px, Side, px};

use crate::clip;
use crate::flashback::contacts::RoomPlay;
use crate::flashback::content::{RingLook, RingMotion};
use crate::flashback::ranks;
use crate::flashback::state::{
    BrainPhase, DrawRank, EncounterState, PairSchedule, Ring, RingPair, RingPath,
};

const FIRST_WAIT_FRAMES: u16 = 74;
const SECOND_WAIT_FRAMES: u16 = 128;

pub(crate) const FIRST_PAIR_DUE: PairSchedule = PairSchedule {
    pair: RingPair::First,
    hold: Frames::of::<FIRST_WAIT_FRAMES>(),
};

const SECOND_PAIR_DUE: PairSchedule = PairSchedule {
    pair: RingPair::Second,
    hold: Frames::of::<SECOND_WAIT_FRAMES>(),
};

const RING_REACH: i32 = 8;
const SAMUS_EDGE: i32 = 5;
const RING_ROWS_TOP: u16 = 16;
const RING_ROWS_END: u16 = 208;
const RING_ROWS: Range<Px> = Wrapping(RING_ROWS_TOP)..Wrapping(RING_ROWS_END);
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

#[derive(Clone, Copy)]
enum RingFate {
    Forming(Ring),
    Moving(Ring),
    Leaves,
    MeetsSamus,
}

struct RingArrival {
    path: RingPath,
    ring: Ring,
}

impl EncounterState {
    pub(crate) fn advance_rings(
        &mut self,
        phase_at_start: Option<BrainPhase>,
        play: &RoomPlay,
        ring_clip: &Program<Clip<RingLook>>,
    ) -> Option<RingKnockback> {
        let arrivals = self.ring_arrivals(ring_clip);
        let fates = self
            .rings
            .map(|path, slot| slot.map(|ring| fate(path, ring, ring_clip, play.samus_x)));
        let knockback = fates
            .values()
            .flatten()
            .find(|fate| matches!(fate, RingFate::MeetsSamus))
            .map(|_| RING_KNOCKBACK);
        let landed = |path, fate: Option<RingFate>| {
            arrived(arrivals.as_ref(), path)
                .or_else(|| fate.and_then(|ending| swept(ending, phase_at_start, ring_clip)))
        };
        self.rings = fates.map(landed);
        knockback
    }

    fn ring_arrivals(&mut self, ring_clip: &Program<Clip<RingLook>>) -> Option<[RingArrival; 2]> {
        let schedule = self.next_pair?;
        match schedule.hold.less_one() {
            Some(hold) => {
                self.next_pair = Some(PairSchedule { hold, ..schedule });
                None
            }
            None => {
                let DuePair { paths, next } = due_pair(schedule.pair);
                let mut taken = ranks::taken(self);
                let arrivals = paths.map(|path| RingArrival {
                    path,
                    ring: spawned(path, ring_clip, ranks::claim(&mut taken)),
                });
                self.next_pair = next;
                Some(arrivals)
            }
        }
    }
}

struct DuePair {
    paths: [RingPath; 2],
    next: Option<PairSchedule>,
}

const fn due_pair(pair: RingPair) -> DuePair {
    match pair {
        RingPair::First => DuePair {
            paths: [RingPath::FirstToward, RingPath::FirstAcross],
            next: Some(SECOND_PAIR_DUE),
        },
        RingPair::Second => DuePair {
            paths: [RingPath::SecondToward, RingPath::SecondAcross],
            next: None,
        },
    }
}

fn spawned(path: RingPath, ring_clip: &Program<Clip<RingLook>>, rank: DrawRank) -> Ring {
    let spawn = ring_start(path).spawn;
    Ring {
        position: Pair {
            x: px(spawn.x),
            y: px(spawn.y),
        },
        clip: clip::advanced(START, ring_clip),
        rank,
    }
}

fn arrived(arrivals: Option<&[RingArrival; 2]>, path: RingPath) -> Option<Ring> {
    arrivals?
        .iter()
        .find(|arrival| arrival.path == path)
        .map(|arrival| arrival.ring)
}

fn swept(
    fate: RingFate,
    phase_at_start: Option<BrainPhase>,
    ring_clip: &Program<Clip<RingLook>>,
) -> Option<Ring> {
    kept_ring(fate, phase_at_start).map(|kept| Ring {
        clip: clip::advanced(kept.clip, ring_clip),
        ..kept
    })
}

const fn kept_ring(fate: RingFate, phase_at_start: Option<BrainPhase>) -> Option<Ring> {
    match (fate, phase_at_start) {
        (RingFate::Moving(_), Some(BrainPhase::Shaking { .. }))
        | (RingFate::Leaves | RingFate::MeetsSamus, _) => None,
        (RingFate::Forming(ring) | RingFate::Moving(ring), _) => Some(ring),
    }
}

fn fate(path: RingPath, ring: Ring, ring_clip: &Program<Clip<RingLook>>, samus_x: Px) -> RingFate {
    let Some(RingLook {
        motion: RingMotion::Moving,
        ..
    }) = ring_clip.showing(ring.clip)
    else {
        return RingFate::Forming(ring);
    };
    let start = ring_start(path);
    let position = Pair {
        x: ring.position.x + start.travel.x,
        y: ring.position.y + start.travel.y,
    };
    let moving = RingFate::Moving(Ring { position, ..ring });
    match start.end {
        RingEnd::MeetsSamus => {
            if is_within_reach(position.x.pixel(), samus_x) {
                RingFate::MeetsSamus
            } else {
                moving
            }
        }
        RingEnd::LeavesRows => {
            if RING_ROWS.contains(&position.y.pixel()) {
                moving
            } else {
                RingFate::Leaves
            }
        }
    }
}

fn is_within_reach(Wrapping(ring_x): Px, Wrapping(samus_x): Px) -> bool {
    i32::from(ring_x).saturating_add(RING_REACH) >= i32::from(samus_x).saturating_sub(SAMUS_EDGE)
}
