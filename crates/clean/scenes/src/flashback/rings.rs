use core::num::Wrapping;
use core::ops::Range;
use serde::{Deserialize, Serialize};
use types::program::{Frames, Program, Step, StepIndex};

use enum_map::EnumMap;
use types::{Fixed, Pair, Parts, Px, Side, px};

use crate::clip;
use crate::flashback::contacts::RoomPlay;
use crate::flashback::ranks;
use crate::flashback::state::{
    BrainPhase, ClipImage, DrawRank, EncounterState, PairSchedule, Ring, RingPair, RingPath,
};
use types::program::clip::{Clip, START, show};

const FIRST_PAIR_WAIT_BEATS: u16 = 74;
const SECOND_PAIR_WAIT_BEATS: u16 = 128;
const RING_IMAGE_HOLD_BEATS: u16 = 10;

pub const FIRST_PAIR_DUE: PairSchedule = PairSchedule {
    pair: RingPair::First,
    hold: Frames::of::<FIRST_PAIR_WAIT_BEATS>(),
};

const SECOND_PAIR_DUE: PairSchedule = PairSchedule {
    pair: RingPair::Second,
    hold: Frames::of::<SECOND_PAIR_WAIT_BEATS>(),
};

const RING_IMAGE_HOLD: Frames = Frames::of::<RING_IMAGE_HOLD_BEATS>();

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingLook {
    pub image: ClipImage,
    #[serde(rename = "moves")]
    pub motion: RingMotion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum RingMotion {
    Forming,
    Moving,
}

impl From<bool> for RingMotion {
    fn from(moves: bool) -> Self {
        if moves { Self::Moving } else { Self::Forming }
    }
}

impl From<RingMotion> for bool {
    fn from(motion: RingMotion) -> Self {
        motion == RingMotion::Moving
    }
}

const FIRST_MOVING_LOOK: StepIndex = StepIndex(3);

const FORMING_PICTURES: [ClipImage; 3] = [ClipImage(1), ClipImage(2), ClipImage(3)];
const MOVING_PICTURES: [ClipImage; 4] = [ClipImage(2), ClipImage(1), ClipImage(2), ClipImage(3)];

pub fn ring_clip() -> Program<Clip<RingLook>> {
    let look = |image, motion| show(RingLook { image, motion }, RING_IMAGE_HOLD);
    let forming = FORMING_PICTURES.map(|picture| look(picture, RingMotion::Forming));
    let moving = MOVING_PICTURES.map(|picture| look(picture, RingMotion::Moving));
    let again = Step::Goto(FIRST_MOVING_LOOK);
    Program(forming.into_iter().chain(moving).chain([again]).collect())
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

pub fn advance(
    state: &mut EncounterState,
    phase_at_start: Option<BrainPhase>,
    play: &RoomPlay,
) -> Option<RingKnockback> {
    let ring_clip = ring_clip();
    let arrivals = arrivals(state, &ring_clip);
    let knockback = sweep(&mut state.rings, &ring_clip, phase_at_start, play.samus_x);
    for (path, ring) in arrivals {
        state.rings[path] = Some(ring);
    }
    knockback
}

fn arrivals(
    state: &mut EncounterState,
    ring_clip: &Program<Clip<RingLook>>,
) -> Vec<(RingPath, Ring)> {
    let Some(schedule) = state.next_pair else {
        return Vec::new();
    };
    if let Some(hold) = schedule.hold.less_one() {
        state.next_pair = Some(PairSchedule { hold, ..schedule });
        return Vec::new();
    }
    let mut taken = ranks::taken(state);
    let arrivals = pair_paths(schedule.pair)
        .into_iter()
        .map(|path| (path, spawned(path, ring_clip, ranks::claim(&mut taken))))
        .collect();
    state.next_pair = after(schedule.pair);
    arrivals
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

fn sweep(
    rings: &mut EnumMap<RingPath, Option<Ring>>,
    ring_clip: &Program<Clip<RingLook>>,
    phase_at_start: Option<BrainPhase>,
    samus_x: Px,
) -> Option<RingKnockback> {
    let mut knockback = None;
    for (path, slot) in rings.iter_mut() {
        let Some(ring) = *slot else {
            continue;
        };
        let fate = fate(path, ring, ring_clip, samus_x);
        *slot = kept_ring(fate, phase_at_start);
        if matches!(fate, RingFate::MeetsSamus) {
            knockback = Some(RING_KNOCKBACK);
        }
    }
    knockback
}

const fn kept_ring(fate: RingFate, phase_at_start: Option<BrainPhase>) -> Option<Ring> {
    if matches!(
        (fate, phase_at_start),
        (RingFate::Moving(_), Some(BrainPhase::Shaking { .. }))
    ) {
        return None;
    }
    match fate {
        RingFate::Forming(ring) | RingFate::Moving(ring) => Some(ring),
        RingFate::Leaves | RingFate::MeetsSamus => None,
    }
}

fn fate(path: RingPath, ring: Ring, ring_clip: &Program<Clip<RingLook>>, samus_x: Px) -> RingFate {
    let moves = matches!(
        ring_clip.showing(ring.clip),
        Some(RingLook {
            motion: RingMotion::Moving,
            ..
        })
    );
    let clip = clip::advanced(ring.clip, ring_clip);
    if !moves {
        return RingFate::Forming(Ring { clip, ..ring });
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
    if stays_in_play {
        RingFate::Moving(Ring {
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
