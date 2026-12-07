use serde::{Deserialize, Serialize};
use types::playback::{PadSample, ScenePhase, TimelinePlace, TimelineProgress};

use crate::playback::content::{PadHold, ScenePad, sample_at};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WholeX(pub u16);

const STOPPING_LINE: WholeX = WholeX(178);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossfadeCount(pub u16);

impl CrossfadeCount {
    pub const ZERO: Self = Self(0);
}

pub trait TurnReadings {
    fn samus_x(&self) -> WholeX;
    fn crossfade(&self) -> CrossfadeCount;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneStart {
    Battle,
    Discovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Handoff {
    StartBattle,
    StartDiscovery,
    StandLeft,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DemoPad {
    pub current: PadSample,
    pub previous: PadSample,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnReport {
    pub handoffs: Vec<Handoff>,
    pub pad: Option<DemoPad>,
}

impl SceneStart {
    fn entered(self) -> ScenePhase {
        match self {
            Self::Battle => ScenePhase::Battle(TimelinePlace::at_start()),
            Self::Discovery => ScenePhase::Approach(TimelinePlace::at_start()),
        }
    }

    const fn handoff(self) -> Handoff {
        match self {
            Self::Battle => Handoff::StartBattle,
            Self::Discovery => Handoff::StartDiscovery,
        }
    }
}

pub fn play_turn(
    phase: &mut ScenePhase,
    scene_pad: &ScenePad,
    start: Option<SceneStart>,
    actor_turn: Option<&dyn TurnReadings>,
) -> TurnReport {
    let mut handoffs = Vec::new();
    if let Some(start) = start {
        *phase = start.entered();
        handoffs.push(start.handoff());
    }
    let issued = actor_turn.and_then(|readings| room_actor_turn(*phase, scene_pad, readings));
    let pad = issued.map(|issued| {
        *phase = issued.phase;
        handoffs.extend(issued.finish);
        issued.pad
    });
    TurnReport { handoffs, pad }
}

struct Issued {
    phase: ScenePhase,
    pad: DemoPad,
    finish: Option<Handoff>,
}

fn room_actor_turn(
    phase: ScenePhase,
    scene_pad: &ScenePad,
    readings: &dyn TurnReadings,
) -> Option<Issued> {
    match phase {
        ScenePhase::Off | ScenePhase::BattleLocked | ScenePhase::Released => None,
        ScenePhase::Battle(place) => Some(battle_turn(place, &scene_pad.battle)),
        ScenePhase::Approach(place) => Some(approach_turn(place, scene_pad, readings.samus_x())),
        ScenePhase::Watch(place) => Some(watch_turn(place, &scene_pad.watch, readings.crossfade())),
    }
}

fn battle_turn(place: TimelinePlace, battle: &[PadHold]) -> Issued {
    sample_at(battle, place.progress).map_or_else(
        || finish(place, Handoff::StandLeft, ScenePhase::BattleLocked),
        |sample| {
            issue(
                ScenePhase::Battle,
                place,
                sample,
                place.progress.after_turn(),
            )
        },
    )
}

fn approach_turn(place: TimelinePlace, scene_pad: &ScenePad, samus_x: WholeX) -> Issued {
    if samus_x < STOPPING_LINE {
        let watch_start = TimelinePlace {
            progress: TimelineProgress::START,
            last: place.last,
        };
        walk(ScenePhase::Watch, watch_start, &scene_pad.watch)
    } else {
        walk(ScenePhase::Approach, place, &scene_pad.approach)
    }
}

fn watch_turn(place: TimelinePlace, watch: &[PadHold], crossfade: CrossfadeCount) -> Issued {
    if crossfade == CrossfadeCount::ZERO {
        finish(place, Handoff::Release, ScenePhase::Released)
    } else {
        walk(ScenePhase::Watch, place, watch)
    }
}

fn walk(
    phase: fn(TimelinePlace) -> ScenePhase,
    place: TimelinePlace,
    timeline: &[PadHold],
) -> Issued {
    let (sample, progress) = sample_at(timeline, place.progress).map_or_else(
        || (PadSample::walking_left(), place.progress),
        |sample| (sample, place.progress.after_turn()),
    );
    issue(phase, place, sample, progress)
}

fn issue(
    phase: fn(TimelinePlace) -> ScenePhase,
    place: TimelinePlace,
    sample: PadSample,
    progress: TimelineProgress,
) -> Issued {
    Issued {
        phase: phase(TimelinePlace {
            progress,
            last: sample,
        }),
        pad: DemoPad {
            current: sample,
            previous: place.last,
        },
        finish: None,
    }
}

fn finish(place: TimelinePlace, handoff: Handoff, ended: ScenePhase) -> Issued {
    Issued {
        phase: ended,
        pad: DemoPad {
            current: PadSample::neutral(),
            previous: place.last,
        },
        finish: Some(handoff),
    }
}
