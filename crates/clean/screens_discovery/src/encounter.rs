use types::Pair;
use types::discovery::{BabyMotion, DiscoveryOrder, DiscoveryState, Egg, Hatchling, Pulse};

use crate::baby::{self, BabyCall};
use crate::drawing::{self, Drawing};
use crate::egg::{self, EggTurn};
use crate::rules::Rules;
use crate::scene::{DiscoveryScene, SoundOffer};
use crate::{pulse, shell, slime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroRequest {
    None,
    StartDiscovery,
    FinishDiscovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Finished,
    Unfinished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadyForPageThree;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub sounds: Vec<SoundOffer>,
    pub cue: Option<ReadyForPageThree>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encounter {
    pub scene: DiscoveryScene,
    rules: Rules,
}

impl Encounter {
    #[must_use]
    pub const fn new(scene: DiscoveryScene) -> Self {
        Self {
            scene,
            rules: Rules::REFERENCE,
        }
    }

    pub fn step(
        &self,
        state: &mut DiscoveryState,
        samus: Pair<i32>,
        request: IntroRequest,
        cut: Cut,
    ) -> Report {
        let mut report = Report {
            sounds: Vec::new(),
            cue: None,
        };
        match request {
            IntroRequest::FinishDiscovery => {
                hide(state);
                return report;
            }
            IntroRequest::StartDiscovery => self.place(state),
            IntroRequest::None => {}
        }
        if cut == Cut::Finished {
            self.finished_frame(state, samus, &mut report);
        }
        report
    }

    #[must_use]
    pub fn drawings(&self, state: &DiscoveryState) -> Vec<Drawing> {
        drawing::drawings(state, &self.scene)
    }

    fn place(&self, state: &mut DiscoveryState) {
        if state.egg == Egg::Absent {
            *state = DiscoveryState {
                egg: Egg::Waiting,
                baby: Some(Hatchling {
                    place: self.scene.home,
                    motion: BabyMotion::Inside,
                    pulse: Pulse::Unseen,
                }),
                order: DiscoveryOrder::SceneFirst,
                ..DiscoveryState::dormant()
            };
        }
    }

    fn finished_frame(&self, state: &mut DiscoveryState, samus: Pair<i32>, report: &mut Report) {
        let (scene, rules) = (&self.scene, &self.rules);
        let turn = egg::advance(&mut state.egg, &scene.shell, rules, samus.x);
        let shown = match turn {
            EggTurn::Hatches(age) => Some(age),
            EggTurn::Unchanged | EggTurn::Opens => None,
        };
        if shown == Some(scene.shell.scatter_at) {
            state.fragments = shell::scatter(&scene.fragments);
            report.sounds.push(scene.hatch_sound);
        }
        shell::fly(&mut state.fragments, &scene.fragments, rules.floor_y);
        if let Some(hatchling) = &mut state.baby {
            let released = shown == Some(scene.shell.release_at);
            match baby::turn(hatchling, &mut state.order, released, samus, rules) {
                BabyCall::Silent => {}
                BabyCall::Cries => report.sounds.push(scene.cry_sound),
                BabyCall::Sheds(anchor) => {
                    state.droplets = slime::shed(&scene.droplets, anchor);
                    report.sounds.push(scene.cry_sound);
                }
            }
            hatchling.pulse = pulse::advanced(hatchling.pulse, &scene.baby);
        }
        slime::fall(
            &mut state.droplets,
            &scene.droplets,
            &scene.splash,
            rules.floor_y,
        );
        if turn == EggTurn::Opens {
            report.cue = Some(ReadyForPageThree);
        }
    }
}

fn hide(state: &mut DiscoveryState) {
    *state = DiscoveryState::dormant();
}
