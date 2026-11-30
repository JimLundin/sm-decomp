use types::Pair;
use types::discovery::{BabyMotion, DiscoveryOrder, DiscoveryState, Egg, Hatchling, Pulse};

use crate::baby::{self, BabyCall};
use crate::drawing::{self, Drawing, PictureGroup, Publication};
use crate::egg::{self, EggTurn};
use crate::room::DiscoveryRoom;
use crate::rules::Rules;
use crate::scene::{DiscoveryScene, SoundOffer};
use crate::{pulse, shell, slime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroRequest {
    None,
    StartDiscovery,
    FinishDiscovery,
}

/// Completion of one cut. A batched `types::FrameEnd` is handled one cut at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Finished,
    Unfinished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadyForPageThree;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report<F> {
    pub sounds: Vec<SoundOffer>,
    pub cue: Option<ReadyForPageThree>,
    pub picture: Publication<F>,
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

    /// Place before deciding room work, take the room turn before motion, and publish last.
    ///
    /// # Errors
    /// Returns the provider's room turn error without changing the encounter snapshot
    /// or requesting figures.
    pub fn step<R: DiscoveryRoom>(
        &self,
        state: &mut DiscoveryState,
        room: &mut R,
        request: IntroRequest,
        cut: Cut,
    ) -> Result<Report<R::Figures>, R::Error> {
        let placed = (request == IntroRequest::StartDiscovery && state.egg == Egg::Absent)
            .then(|| self.placed());
        let view =
            if cut == Cut::Finished && Self::room_turn_pending(placed.as_ref().unwrap_or(state)) {
                Some(room.turn()?)
            } else {
                None
            };
        if let Some(placed) = placed {
            *state = placed;
        }

        let mut report = Report {
            sounds: Vec::new(),
            cue: None,
            picture: Publication::Unpublished,
        };
        if let Some(view) = view {
            if request == IntroRequest::FinishDiscovery {
                hide(state);
            } else {
                self.finished_frame(state, view.centre, &mut report);
            }
            report.picture = self.publish(state, room, view.scroll);
        } else if cut == Cut::Finished {
            report.picture = Publication::Empty;
        }
        Ok(report)
    }

    /// Whether an interrupted cut has a room turn to resume, using only carried visibility.
    #[must_use]
    pub const fn room_turn_pending(state: &DiscoveryState) -> bool {
        matches!(
            state.order,
            DiscoveryOrder::SceneFirst | DiscoveryOrder::SamusFirst
        )
    }

    fn publish<R: DiscoveryRoom>(
        &self,
        state: &DiscoveryState,
        room: &mut R,
        scroll: Pair<i32>,
    ) -> Publication<R::Figures> {
        let encounter_first = match state.order {
            DiscoveryOrder::Hidden => return Publication::Empty,
            DiscoveryOrder::SceneFirst => true,
            DiscoveryOrder::SamusFirst => false,
        };
        let encounter = PictureGroup::Encounter(self.drawings(state));
        let room = PictureGroup::Room(room.figures());
        let groups = if encounter_first {
            [encounter, room]
        } else {
            [room, encounter]
        };
        Publication::Visible { scroll, groups }
    }

    /// Inspect encounter drawings in a snapshot without publishing a picture or requesting room work.
    #[must_use]
    pub fn drawings(&self, state: &DiscoveryState) -> Vec<Drawing> {
        drawing::drawings(state, &self.scene)
    }

    fn placed(&self) -> DiscoveryState {
        DiscoveryState {
            egg: Egg::Waiting,
            baby: Some(Hatchling {
                place: self.scene.home,
                motion: BabyMotion::Inside,
                pulse: Pulse::Unseen,
            }),
            order: DiscoveryOrder::SceneFirst,
            ..DiscoveryState::dormant()
        }
    }

    fn finished_frame<F>(
        &self,
        state: &mut DiscoveryState,
        samus: Pair<i32>,
        report: &mut Report<F>,
    ) {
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
