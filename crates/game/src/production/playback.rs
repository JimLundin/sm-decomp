use data::assets::playback;
pub use scenes::playback::{
    ActorTurn as TurnReport, Authority, CrossfadeCount, DemoPad, Handoff, SceneStart, WholeX,
};
use scenes::playback::{PadAction, ScenePad, ScenePhase, TimelineFault, TurnReadings};
use types::{Buttons, Set, button};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content(ScenePad);

impl TryFrom<playback::ScenePad> for Content {
    type Error = TimelineFault;

    fn try_from(pad: playback::ScenePad) -> Result<Self, Self::Error> {
        ScenePad::new(pad.battle, pad.approach, pad.watch).map(Self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Playback {
    phase: ScenePhase,
}

impl Content {
    pub(in crate::production) fn accepts_phase(&self, phase: ScenePhase) -> bool {
        self.0.accepts_phase(phase)
    }

    fn start(&self, phase: &mut ScenePhase, scene: SceneStart) -> Option<Handoff> {
        let report = scenes::playback::play_turn(phase, &self.0, Some(scene), None);
        report.handoffs.first().copied()
    }

    fn actor_turn(&self, phase: &mut ScenePhase, readings: TurnReadings) -> TurnReport {
        scenes::playback::play_actor_turn(phase, &self.0, readings)
    }
}

impl Playback {
    pub const OFF: Self = Self {
        phase: ScenePhase::Off,
    };

    #[must_use]
    pub const fn phase(&self) -> ScenePhase {
        self.phase
    }

    #[must_use]
    pub fn start(&mut self, content: &Content, scene: SceneStart) -> Option<Handoff> {
        start(&mut self.phase, content, scene)
    }

    #[must_use]
    pub fn turn(&mut self, content: &Content, x: WholeX, fade: CrossfadeCount) -> TurnReport {
        actor_turn(&mut self.phase, content, x, fade)
    }
}

fn start(phase: &mut ScenePhase, content: &Content, scene: SceneStart) -> Option<Handoff> {
    content.start(phase, scene)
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
    let readings = TurnReadings {
        samus_x: x,
        crossfade: fade,
    };
    content.actor_turn(phase, readings)
}

struct Binding {
    action: PadAction,
    button: Buttons,
}

#[must_use]
pub fn buttons(actions: Set<PadAction>) -> Buttons {
    let bindings = [
        Binding {
            action: PadAction::Left,
            button: button::LEFT,
        },
        Binding {
            action: PadAction::Jump,
            button: button::JUMP,
        },
        Binding {
            action: PadAction::Fire,
            button: button::SHOOT,
        },
        Binding {
            action: PadAction::AimUp,
            button: button::AIM_UP,
        },
    ];
    bindings
        .into_iter()
        .filter(|row| actions.contains(row.action))
        .fold(Buttons::default(), |bits, row| bits.union(row.button))
}
