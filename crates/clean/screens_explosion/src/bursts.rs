use core::num;

use enum_map::EnumMap;
use types::explosion::{
    Burst, BurstGroup, BurstId, BurstTrack, ExplosionState, PictureAge, SampleAge, SampleLook,
    SpriteDrawing,
};
use types::plane::fixed_at;
use types::{Fixed, Pair};

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    offset: Pair<Fixed>,
    first_picture_delay: u8,
}

const fn placed(x: i16, y: i16, first_picture_delay: u8) -> Placement {
    Placement {
        offset: Pair {
            x: fixed_at(x),
            y: fixed_at(y),
        },
        first_picture_delay,
    }
}

const AT_ONCE: u8 = 1;

const FIRST_GROUP: [Placement; 5] = [
    placed(16, -16, 1),
    placed(-16, 16, 16),
    placed(16, 16, 32),
    placed(-16, -16, 48),
    placed(0, 0, 64),
];

const MIDDLE_GROUP: [Placement; 6] = [
    placed(14, -8, AT_ONCE),
    placed(8, 12, AT_ONCE),
    placed(-16, 12, AT_ONCE),
    placed(-8, -14, AT_ONCE),
    placed(0, 0, AT_ONCE),
    placed(16, 14, AT_ONCE),
];

const LAST_GROUP: [Placement; 4] = [
    placed(8, -4, 1),
    placed(12, 8, 4),
    placed(-8, -10, 8),
    placed(-12, 12, 16),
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
    Every { frames: u32, until: PictureAge },
}

#[derive(Clone, Copy, Debug)]
struct Wave {
    group: BurstGroup,
    starts: PictureAge,
    cadence: Cadence,
    placements: &'static [Placement],
}

const LAST_GROUP_AGE: PictureAge = PictureAge(273);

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
            frames: 12,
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

impl Wave {
    fn due_at(&self, age: PictureAge) -> Vec<(usize, Placement)> {
        let indexed = self.placements.iter().copied().enumerate();
        match self.cadence {
            Cadence::Together => indexed.filter(|_| age == self.starts).collect(),
            Cadence::Every { frames, until } => {
                let launch = age
                    .0
                    .checked_sub(self.starts.0)
                    .filter(|since| age < until && since.checked_rem(frames) == Some(0))
                    .and_then(|since| since.checked_div(frames))
                    .and_then(|index| usize::try_from(index).ok());
                indexed
                    .filter(|&(index, _)| Some(index) == launch)
                    .collect()
            }
        }
    }
}

#[must_use]
pub const fn screen_anchor(pivot: Pair<i16>, scroll: Pair<i16>) -> Pair<Fixed> {
    Pair {
        x: fixed_at(pivot.x.wrapping_sub(scroll.x)),
        y: fixed_at(pivot.y.wrapping_sub(scroll.y)),
    }
}

fn launch(
    bursts: &mut Vec<Burst>,
    group: BurstGroup,
    index: usize,
    placement: Placement,
    anchor: Pair<Fixed>,
) {
    let occurrence = u8::try_from(index)
        .ok()
        .and_then(|index| num::NonZeroU8::MIN.checked_add(index));
    if let Some(occurrence) = occurrence {
        bursts.push(Burst {
            id: BurstId { group, occurrence },
            age: SampleAge(i16::from(placement.first_picture_delay).wrapping_neg()),
            position: Pair {
                x: anchor.x + placement.offset.x,
                y: anchor.y + placement.offset.y,
            },
        });
    }
}

pub fn launch_final(bursts: &mut Vec<Burst>, center: Pair<Fixed>) {
    launch(bursts, BurstGroup::Final, 0, FINAL_BURST, center);
}

pub fn launch_scheduled(state: &mut ExplosionState, pivot: Pair<i16>) {
    let anchor = screen_anchor(pivot, state.pose.whole_pixels());
    for wave in &WAVES {
        for (index, placement) in wave.due_at(state.age) {
            launch(&mut state.bursts, wave.group, index, placement, anchor);
        }
    }
}

pub fn update(bursts: &mut Vec<Burst>, tracks: &EnumMap<BurstGroup, BurstTrack>) {
    for burst in bursts.iter_mut() {
        burst.position.x += BURST_DRIFT.x;
        burst.position.y += BURST_DRIFT.y;
        burst.age = SampleAge(burst.age.0.saturating_add(1));
    }
    bursts.retain(|burst| !finished(&tracks[burst.id.group], burst.age));
    bursts.sort_by_key(|burst| burst.id);
}

fn pass_frames(track: &BurstTrack) -> u32 {
    track
        .samples
        .iter()
        .map(|sample| u32::from(sample.frames.get()))
        .sum()
}

fn finished(track: &BurstTrack, age: SampleAge) -> bool {
    let track_frames = pass_frames(track).saturating_mul(u32::from(track.passes.get()));
    u32::try_from(age.0).is_ok_and(|played| played >= track_frames)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurstFrame {
    Hidden,
    Showing(usize),
}

#[must_use]
pub fn burst_frame(track: &BurstTrack, age: SampleAge) -> BurstFrame {
    let Some(in_pass) = u32::try_from(age.0)
        .ok()
        .and_then(|played| played.checked_rem(pass_frames(track)))
    else {
        return BurstFrame::Hidden;
    };
    let sample_ends = track.samples.iter().scan(0_u32, |end, sample| {
        *end = end.saturating_add(u32::from(sample.frames.get()));
        Some(*end)
    });
    let Some(index) = sample_ends.into_iter().position(|end| in_pass < end) else {
        return BurstFrame::Hidden;
    };
    match track.samples.get(index).map(|sample| &sample.look) {
        Some(SampleLook::Drawing(_)) => BurstFrame::Showing(index),
        Some(SampleLook::Blank) | None => BurstFrame::Hidden,
    }
}

pub fn shown_drawing(track: &BurstTrack, age: SampleAge) -> Option<&SpriteDrawing> {
    let BurstFrame::Showing(index) = burst_frame(track, age) else {
        return None;
    };
    match &track.samples.get(index)?.look {
        SampleLook::Drawing(drawing) => Some(drawing),
        SampleLook::Blank => None,
    }
}
