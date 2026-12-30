use serde::{Deserialize, Serialize};

use super::content::{ScenePad, Timeline};
use super::state::{PadSample, ScenePhase, TimelinePlace, TimelineProgress};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WholeX(pub u16);

const STOPPING_LINE: WholeX = WholeX(178);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossfadeCount(pub u16);

impl CrossfadeCount {
    pub const ZERO: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnReadings {
    pub samus_x: WholeX,
    pub crossfade: CrossfadeCount,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Authority {
    Outside,
    Controlled,
    BattleLocked,
    Releasing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorTurn {
    pub pad: Option<DemoPad>,
    pub handoff: Option<Handoff>,
    pub authority: Authority,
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

impl ScenePhase {
    pub fn play_turn(
        &mut self,
        scene_pad: &ScenePad,
        start: Option<SceneStart>,
        actor_turn: Option<TurnReadings>,
    ) -> TurnReport {
        if let Some(initial) = start {
            *self = initial.entered();
        }
        let actor = actor_turn.map(|readings| self.play_actor_turn(scene_pad, readings));
        TurnReport {
            handoffs: start
                .map(SceneStart::handoff)
                .into_iter()
                .chain(actor.and_then(|turn| turn.handoff))
                .collect(),
            pad: actor.and_then(|turn| turn.pad),
        }
    }

    pub fn play_actor_turn(&mut self, scene_pad: &ScenePad, readings: TurnReadings) -> ActorTurn {
        match room_actor_turn(*self, scene_pad, readings) {
            ActorBeat::Idle(authority) => ActorTurn {
                pad: None,
                handoff: None,
                authority,
            },
            ActorBeat::Issued(Issued {
                phase: next,
                report,
            }) => {
                *self = next;
                report
            }
        }
    }
}

struct Issued {
    phase: ScenePhase,
    report: ActorTurn,
}

enum ActorBeat {
    Idle(Authority),
    Issued(Issued),
}

fn room_actor_turn(phase: ScenePhase, scene_pad: &ScenePad, readings: TurnReadings) -> ActorBeat {
    match phase {
        ScenePhase::Off | ScenePhase::Released => ActorBeat::Idle(Authority::Outside),
        ScenePhase::BattleLocked => ActorBeat::Idle(Authority::BattleLocked),
        ScenePhase::Battle(place) => ActorBeat::Issued(battle_turn(place, &scene_pad.battle)),
        ScenePhase::Approach(place) => {
            ActorBeat::Issued(approach_turn(place, scene_pad, readings.samus_x))
        }
        ScenePhase::Watch(place) => {
            ActorBeat::Issued(watch_turn(place, &scene_pad.watch, readings.crossfade))
        }
    }
}

fn battle_turn(place: TimelinePlace, battle: &Timeline) -> Issued {
    let Some(sample) = battle.sample_at(place.progress) else {
        return finish(place, &Finish::Battle);
    };
    issue(
        IssuedPhase::Battle,
        place,
        sample,
        place.progress.after_turn(),
    )
}

fn approach_turn(place: TimelinePlace, scene_pad: &ScenePad, samus_x: WholeX) -> Issued {
    if samus_x < STOPPING_LINE {
        let watch_start = TimelinePlace {
            progress: TimelineProgress::START,
            last: place.last,
        };
        walk(IssuedPhase::Watch, watch_start, &scene_pad.watch)
    } else {
        walk(IssuedPhase::Approach, place, &scene_pad.approach)
    }
}

fn watch_turn(place: TimelinePlace, watch: &Timeline, crossfade: CrossfadeCount) -> Issued {
    if crossfade == CrossfadeCount::ZERO {
        finish(place, &Finish::Discovery)
    } else {
        walk(IssuedPhase::Watch, place, watch)
    }
}

enum IssuedPhase {
    Battle,
    Approach,
    Watch,
}

impl IssuedPhase {
    const fn at(self, place: TimelinePlace) -> ScenePhase {
        match self {
            Self::Battle => ScenePhase::Battle(place),
            Self::Approach => ScenePhase::Approach(place),
            Self::Watch => ScenePhase::Watch(place),
        }
    }
}

fn walk(phase: IssuedPhase, place: TimelinePlace, timeline: &Timeline) -> Issued {
    let Some(sample) = timeline.sample_at(place.progress) else {
        return issue(phase, place, PadSample::walking_left(), place.progress);
    };
    issue(phase, place, sample, place.progress.after_turn())
}

const fn issue(
    phase: IssuedPhase,
    place: TimelinePlace,
    sample: PadSample,
    progress: TimelineProgress,
) -> Issued {
    Issued {
        phase: phase.at(TimelinePlace {
            progress,
            last: sample,
        }),
        report: ActorTurn {
            pad: Some(DemoPad {
                current: sample,
                previous: place.last,
            }),
            handoff: None,
            authority: Authority::Controlled,
        },
    }
}

enum Finish {
    Battle,
    Discovery,
}

fn finish(place: TimelinePlace, finish: &Finish) -> Issued {
    let current = PadSample::neutral();
    let pad = Some(DemoPad {
        current,
        previous: place.last,
    });
    match finish {
        Finish::Battle => Issued {
            phase: ScenePhase::BattleLocked,
            report: ActorTurn {
                pad,
                handoff: Some(Handoff::StandLeft),
                authority: Authority::Controlled,
            },
        },
        Finish::Discovery => Issued {
            phase: ScenePhase::Released,
            report: ActorTurn {
                pad,
                handoff: Some(Handoff::Release),
                authority: Authority::Releasing,
            },
        },
    }
}
