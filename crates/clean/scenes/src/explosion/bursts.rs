use core::num;
use std::collections::BTreeSet;

use super::report::ExplosionRefusal;
use crate::explosion::state::{
    Burst, BurstGroup, BurstId, BurstShow, BurstTrack, ExplosionState, PictureAge, SpriteDrawing,
};
use enum_map::EnumMap;
use render::plane::fixed_at;
use types::bounded::subtract_words;
use types::program::clip;
use types::{Fixed, Pair, program};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Placement {
    offset: Pair<Fixed>,
    first_picture_delay: program::Frames,
}

const fn placed(x: i16, y: i16, first_picture_delay: program::Frames) -> Placement {
    Placement {
        offset: Pair {
            x: fixed_at(x),
            y: fixed_at(y),
        },
        first_picture_delay,
    }
}

const AT_ONCE: program::Frames = program::Frames::ONE;
const FIRST_SECOND_FRAMES: u16 = 16;
const FIRST_SECOND_DELAY: program::Frames = program::Frames::of::<FIRST_SECOND_FRAMES>();
const FIRST_THIRD_FRAMES: u16 = 32;
const FIRST_THIRD_DELAY: program::Frames = program::Frames::of::<FIRST_THIRD_FRAMES>();
const FIRST_FOURTH_FRAMES: u16 = 48;
const FIRST_FOURTH_DELAY: program::Frames = program::Frames::of::<FIRST_FOURTH_FRAMES>();
const FIRST_FIFTH_FRAMES: u16 = 64;
const FIRST_FIFTH_DELAY: program::Frames = program::Frames::of::<FIRST_FIFTH_FRAMES>();
const FIRST_GROUP: [Placement; 5] = [
    placed(16, -16, AT_ONCE),
    placed(-16, 16, FIRST_SECOND_DELAY),
    placed(16, 16, FIRST_THIRD_DELAY),
    placed(-16, -16, FIRST_FOURTH_DELAY),
    placed(0, 0, FIRST_FIFTH_DELAY),
];

const MIDDLE_GROUP: [Placement; 6] = [
    placed(14, -8, AT_ONCE),
    placed(8, 12, AT_ONCE),
    placed(-16, 12, AT_ONCE),
    placed(-8, -14, AT_ONCE),
    placed(0, 0, AT_ONCE),
    placed(16, 14, AT_ONCE),
];

const LAST_SECOND_FRAMES: u16 = 4;
const LAST_SECOND_DELAY: program::Frames = program::Frames::of::<LAST_SECOND_FRAMES>();
const LAST_THIRD_FRAMES: u16 = 8;
const LAST_THIRD_DELAY: program::Frames = program::Frames::of::<LAST_THIRD_FRAMES>();
const LAST_FOURTH_FRAMES: u16 = 16;
const LAST_FOURTH_DELAY: program::Frames = program::Frames::of::<LAST_FOURTH_FRAMES>();
const LAST_GROUP: [Placement; 4] = [
    placed(8, -4, AT_ONCE),
    placed(12, 8, LAST_SECOND_DELAY),
    placed(-8, -10, LAST_THIRD_DELAY),
    placed(-12, 12, LAST_FOURTH_DELAY),
];

const FINAL_BURST: Placement = placed(0, 0, AT_ONCE);

const BURST_DRIFT_X: u32 = 16_384;
const BURST_DRIFT_Y: i32 = -4_096;
const BURST_DRIFT: Pair<Fixed> = Pair {
    x: num::Wrapping(BURST_DRIFT_X),
    y: num::Wrapping(BURST_DRIFT_Y.cast_unsigned()),
};

#[derive(Clone, Copy, Debug)]
enum Cadence {
    Together,
    Every {
        frames: num::NonZeroU32,
        until: PictureAge,
    },
}

#[derive(Clone, Copy, Debug)]
struct Wave {
    group: BurstGroup,
    starts: PictureAge,
    cadence: Cadence,
    placements: &'static [Placement],
}

const LAST_GROUP_AGE: PictureAge = PictureAge(273);
const MIDDLE_INTERVAL_FRAMES: u32 = 12;
const MIDDLE_INTERVAL: num::NonZeroU32 = num::NonZeroU32::new(MIDDLE_INTERVAL_FRAMES).unwrap();

const WAVES: [Wave; 3] = [
    Wave {
        group: BurstGroup::First,
        starts: PictureAge(129),
        cadence: Cadence::Together,
        placements: &FIRST_GROUP,
    },
    Wave {
        group: BurstGroup::Middle,
        starts: PictureAge(210),
        cadence: Cadence::Every {
            frames: MIDDLE_INTERVAL,
            until: LAST_GROUP_AGE,
        },
        placements: &MIDDLE_GROUP,
    },
    Wave {
        group: BurstGroup::Last,
        starts: LAST_GROUP_AGE,
        cadence: Cadence::Together,
        placements: &LAST_GROUP,
    },
];

struct ScheduledBurst {
    id: BurstId,
    placement: Placement,
}

impl PictureAge {
    const fn elapsed_since(self, start: Self) -> Option<u32> {
        let Self(origin) = start;
        self.0.checked_sub(origin)
    }
}

impl Wave {
    fn due_at(&self, age: PictureAge) -> Vec<ScheduledBurst> {
        let indexed = self.placements.iter().copied().enumerate();
        let launch = match self.cadence {
            Cadence::Together => None,
            Cadence::Every { frames, until } => age
                .elapsed_since(self.starts)
                .filter(|since| age < until && since.checked_rem(frames.get()) == Some(0))
                .and_then(|since| since.checked_div(frames.get()))
                .and_then(|index| usize::try_from(index).ok()),
        };
        indexed
            .filter(|&(index, _)| match self.cadence {
                Cadence::Together => age == self.starts,
                Cadence::Every { .. } => Some(index) == launch,
            })
            .filter_map(|(index, placement)| self.scheduled(index, placement))
            .collect()
    }

    fn scheduled(&self, index: usize, placement: Placement) -> Option<ScheduledBurst> {
        let occurrence = num::NonZeroU8::MIN.checked_add(u8::try_from(index).ok()?)?;
        let id = BurstId {
            group: self.group,
            occurrence,
        };
        Some(ScheduledBurst { id, placement })
    }
}

#[must_use]
pub(crate) const fn screen_anchor(pivot: Pair<i16>, scroll: Pair<i16>) -> Pair<Fixed> {
    Pair {
        x: fixed_at(
            subtract_words(pivot.x.cast_unsigned(), scroll.x.cast_unsigned()).cast_signed(),
        ),
        y: fixed_at(
            subtract_words(pivot.y.cast_unsigned(), scroll.y.cast_unsigned()).cast_signed(),
        ),
    }
}

fn launched(id: BurstId, placement: Placement, anchor: Pair<Fixed>) -> Burst {
    Burst {
        id,
        cursor: program::Cursor {
            hold: placement.first_picture_delay,
            ..clip::START
        },
        position: Pair {
            x: anchor.x + placement.offset.x,
            y: anchor.y + placement.offset.y,
        },
    }
}

pub(crate) fn launch_final(bursts: &mut Vec<Burst>, center: Pair<Fixed>) {
    let id = BurstId {
        group: BurstGroup::Final,
        occurrence: num::NonZeroU8::MIN,
    };
    bursts.push(launched(id, FINAL_BURST, center));
}

pub(crate) fn launch_scheduled(state: &mut ExplosionState, pivot: Pair<i16>) {
    let anchor = screen_anchor(pivot, state.pose.whole_pixels());
    for wave in &WAVES {
        state.bursts.extend(
            wave.due_at(state.age)
                .into_iter()
                .map(|ScheduledBurst { id, placement }| launched(id, placement, anchor)),
        );
    }
}

impl Burst {
    fn advance(&mut self, tracks: &EnumMap<BurstGroup, BurstTrack>) -> Option<program::Cursor> {
        self.position = Pair {
            x: self.position.x + BURST_DRIFT.x,
            y: self.position.y + BURST_DRIFT.y,
        };
        let program = tracks[self.id.group].program();
        self.cursor = clip::run(self.cursor, program).after?;
        Some(self.cursor)
    }
}

pub(crate) fn update(bursts: &mut Vec<Burst>, tracks: &EnumMap<BurstGroup, BurstTrack>) {
    bursts.retain_mut(|burst| burst.advance(tracks).is_some());
    sort_frontmost_first(bursts);
}

pub(crate) fn sort_frontmost_first(bursts: &mut [Burst]) {
    bursts.sort_by(front_to_back);
}

fn front_to_back(front: &Burst, back: &Burst) -> core::cmp::Ordering {
    depth(front.id.group)
        .cmp(&depth(back.id.group))
        .then(front.id.occurrence.cmp(&back.id.occurrence))
}

const fn depth(group: BurstGroup) -> u8 {
    match group {
        BurstGroup::Final => 0,
        BurstGroup::First => 1,
        BurstGroup::Middle => 2,
        BurstGroup::Last => 3,
    }
}

pub(crate) fn validate(
    bursts: &[Burst],
    tracks: Option<&EnumMap<BurstGroup, BurstTrack>>,
) -> Result<(), ExplosionRefusal> {
    bursts
        .iter()
        .try_fold(BTreeSet::new(), |ids, burst| admit(ids, burst, tracks))
        .and(Ok(()))
}

fn admit(
    mut seen: BTreeSet<BurstId>,
    burst: &Burst,
    tracks: Option<&EnumMap<BurstGroup, BurstTrack>>,
) -> Result<BTreeSet<BurstId>, ExplosionRefusal> {
    if seen.insert(burst.id) {
        tracks
            .filter(|available| available[burst.id.group].is_cursor_valid(burst.cursor))
            .ok_or(ExplosionRefusal::InvalidBurstCursor(burst.id))
            .and(Ok(seen))
    } else {
        Err(ExplosionRefusal::DuplicateBurstId(burst.id))
    }
}

pub(crate) fn shown_drawing(track: &BurstTrack, cursor: program::Cursor) -> Option<&SpriteDrawing> {
    match track.program().showing(cursor)? {
        BurstShow::Drawing(drawing) => Some(drawing),
        BurstShow::Blank => None,
    }
}
