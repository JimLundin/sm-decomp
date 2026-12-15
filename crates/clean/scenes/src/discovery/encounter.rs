use crate::cut::CutEnd;
use crate::discovery::state::{BabyMotion, DiscoveryOrder, DiscoveryState, Egg, Hatchling, Pulse};
use crate::intro::{DiscoveryReply, DiscoveryRequest};
use types::Pair;

use crate::discovery::baby::{self, BabyCall, HatchRelease};
use crate::discovery::drawing::{self, DiscoveryDrawing, PictureGroup, Publication};
use crate::discovery::egg::{self, EggTurn};
use crate::discovery::room::{DiscoveryRoom, RoomView};
use crate::discovery::rules::Rules;
use crate::discovery::scene::{DiscoveryScene, SoundOffer};
use crate::discovery::{pulse, shell, slime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub end: CutEnd,
    pub request: Option<DiscoveryRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryReport<F> {
    pub sounds: Vec<SoundOffer>,
    pub reply: DiscoveryReply,
    pub picture: Publication<F>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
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

    pub fn step<R: DiscoveryRoom>(
        &self,
        state: &mut DiscoveryState,
        room: &mut R,
        Cut { request, end }: Cut,
    ) -> Result<DiscoveryReport<R::Figures>, R::Error> {
        let placed =
            if request == Some(DiscoveryRequest::StartDiscovery) && state.egg == Egg::Absent {
                Some(self.placed())
            } else {
                None
            };
        let view = if end == CutEnd::Finished
            && Self::room_turn_pending(placed.as_ref().unwrap_or(state))
        {
            Some(room.turn()?)
        } else {
            None
        };
        if let Some(placed) = placed {
            *state = placed;
        }

        let mut report = DiscoveryReport {
            sounds: Vec::new(),
            reply: DiscoveryReply::Playing,
            picture: match end {
                CutEnd::Finished => Publication::Empty,
                CutEnd::Unfinished => Publication::Unpublished,
            },
        };
        let Some(RoomView { centre, scroll }) = view else {
            return Ok(report);
        };
        if request == Some(DiscoveryRequest::FinishDiscovery) {
            *state = DiscoveryState::dormant();
        } else {
            self.finished_frame(state, centre, &mut report);
        }
        report.picture = self.publish(state, room, scroll);
        Ok(report)
    }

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

    #[must_use]
    pub fn drawings(&self, state: &DiscoveryState) -> Vec<DiscoveryDrawing> {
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
        report: &mut DiscoveryReport<F>,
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
        let release = if shown == Some(scene.shell.release_at) {
            HatchRelease::Released
        } else {
            HatchRelease::Inside
        };
        let call = baby::turn(state, release, samus, rules);
        match call {
            BabyCall::Silent => {}
            BabyCall::Cries => report.sounds.push(scene.cry_sound),
            BabyCall::Sheds(anchor) => {
                state.droplets = slime::shed(&scene.droplets, anchor);
                report.sounds.push(scene.cry_sound);
            }
        }
        if let Some(hatchling) = &mut state.baby {
            hatchling.pulse = pulse::advanced(hatchling.pulse, &scene.baby);
        }
        slime::fall(
            &mut state.droplets,
            &scene.droplets,
            &scene.splash,
            rules.floor_y,
        );
        if turn == EggTurn::Opens {
            report.reply = DiscoveryReply::ReadyForPageThree;
        }
    }
}
