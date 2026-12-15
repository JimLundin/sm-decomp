use data::assets::playback as asset;
pub use scenes::playback::{CrossfadeCount, DemoPad, Handoff, SceneStart, WholeX};
use scenes::playback::{PadHold, ScenePad, TurnReadings};
use types::playback::PadAction;
pub use types::playback::ScenePhase;
use types::{Buttons, Set, button};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content(ScenePad);

impl From<asset::ScenePad> for Content {
    fn from(pad: asset::ScenePad) -> Self {
        let holds = |timeline: Vec<asset::PadHold>| {
            timeline
                .into_iter()
                .map(|hold| PadHold {
                    turns: hold.turns,
                    sample: hold.sample,
                })
                .collect()
        };
        Self(ScenePad {
            battle: holds(pad.battle),
            approach: holds(pad.approach),
            watch: holds(pad.watch),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playback {
    content: Content,
    phase: ScenePhase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    Outside,
    Controlled,
    BattleLocked,
    Releasing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnReport {
    pub pad: Option<DemoPad>,
    pub handoff: Option<Handoff>,
    pub authority: Authority,
}

impl Playback {
    #[must_use]
    pub fn new(content: asset::ScenePad) -> Self {
        Self {
            content: content.into(),
            phase: ScenePhase::Off,
        }
    }

    #[must_use]
    pub const fn phase(&self) -> ScenePhase {
        self.phase
    }

    #[must_use]
    pub fn start(&mut self, scene: SceneStart) -> Option<Handoff> {
        start(&mut self.phase, &self.content, scene)
    }

    #[must_use]
    pub fn turn(&mut self, x: WholeX, fade: CrossfadeCount) -> TurnReport {
        actor_turn(&mut self.phase, &self.content, x, fade)
    }
}

fn start(phase: &mut ScenePhase, content: &Content, scene: SceneStart) -> Option<Handoff> {
    let report = scenes::playback::play_turn(phase, &content.0, Some(scene), None);
    report.handoffs.first().copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub start: Option<SceneStart>,
    pub actor: Option<(WholeX, CrossfadeCount)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutReport {
    pub start: Option<Handoff>,
    pub actor: Option<TurnReport>,
}

pub(super) fn advance(phase: &mut ScenePhase, content: &Content, cut: Cut) -> CutReport {
    CutReport {
        start: cut.start.and_then(|scene| start(phase, content, scene)),
        actor: cut
            .actor
            .map(|(x, fade)| actor_turn(phase, content, x, fade)),
    }
}

pub(super) fn valid_phase(phase: ScenePhase, content: &Content) -> bool {
    let (place, timeline) = match phase {
        ScenePhase::Battle(place) => (place, &content.0.battle),
        ScenePhase::Approach(place) => (place, &content.0.approach),
        ScenePhase::Watch(place) => (place, &content.0.watch),
        ScenePhase::Off | ScenePhase::BattleLocked | ScenePhase::Released => return true,
    };
    let turns = timeline.iter().try_fold(0_u32, |total, hold| {
        total.checked_add(u32::from(hold.turns.get()))
    });
    let pad = place.last;
    turns.iter().any(|&turns| place.progress.0 <= turns)
        && pad
            .pressed
            .iter()
            .all(|(action, pressed)| !*pressed || pad.held[action])
}

pub(super) fn actor_turn(
    phase: &mut ScenePhase,
    content: &Content,
    x: WholeX,
    fade: CrossfadeCount,
) -> TurnReport {
    let before = *phase;
    let report = scenes::playback::play_turn(phase, &content.0, None, Some(&Readings(x, fade)));
    let authority = match (before, *phase) {
        (ScenePhase::Off | ScenePhase::Released, _) => Authority::Outside,
        (ScenePhase::BattleLocked, _) => Authority::BattleLocked,
        (_, ScenePhase::Released) => Authority::Releasing,
        _ => Authority::Controlled,
    };
    TurnReport {
        pad: report.pad,
        handoff: report.handoffs.first().copied(),
        authority,
    }
}

struct Readings(WholeX, CrossfadeCount);

impl TurnReadings for Readings {
    fn samus_x(&self) -> WholeX {
        self.0
    }

    fn crossfade(&self) -> CrossfadeCount {
        self.1
    }
}

#[must_use]
pub fn buttons(actions: Set<PadAction>) -> Buttons {
    let bindings = [
        (PadAction::Left, button::LEFT),
        (PadAction::Jump, button::JUMP),
        (PadAction::Fire, button::SHOOT),
        (PadAction::AimUp, button::AIM_UP),
    ];
    Buttons(
        bindings
            .into_iter()
            .filter(|(action, _)| actions[*action])
            .fold(0, |bits, (_, button)| bits | button.0),
    )
}
