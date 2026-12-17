use data::assets::playback as asset;
pub use scenes::playback::{
    ActorTurn as TurnReport, Authority, CrossfadeCount, DemoPad, Handoff, SceneStart, WholeX,
};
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

impl Content {
    pub(super) fn accepts_phase(&self, phase: ScenePhase) -> bool {
        self.0.accepts_phase(phase)
    }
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

pub(super) fn actor_turn(
    phase: &mut ScenePhase,
    content: &Content,
    x: WholeX,
    fade: CrossfadeCount,
) -> TurnReport {
    scenes::playback::play_actor_turn(phase, &content.0, &Readings(x, fade))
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
