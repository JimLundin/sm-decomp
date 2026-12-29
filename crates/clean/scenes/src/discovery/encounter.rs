use crate::cut::CutEnd;
use crate::discovery::state::{BabyMotion, DiscoveryOrder, DiscoveryState, Egg, Hatchling, Pulse};
use crate::intro::{DiscoveryReply, DiscoveryRequest};
use sound::EffectOffer;
use types::Pair;

use crate::discovery::baby::{BabyCall, HatchRelease};
use crate::discovery::drawing::{self, DiscoveryDrawing, PictureGroup, Publication};
use crate::discovery::egg::{self, EggAdvance, EggTurn};
use crate::discovery::room::{DiscoveryRoom, RoomView};
use crate::discovery::rules::Rules;
use crate::discovery::scene::DiscoveryScene;
use crate::discovery::{pulse, shell, slime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub end: CutEnd,
    pub request: Option<DiscoveryRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryReport<F> {
    pub state: DiscoveryState,
    pub sounds: Vec<EffectOffer>,
    pub reply: DiscoveryReply,
    pub picture: Publication<F>,
}

impl<F> DiscoveryReport<F> {
    const fn quiet(state: DiscoveryState, picture: Publication<F>) -> Self {
        Self {
            state,
            sounds: Vec::new(),
            reply: DiscoveryReply::Playing,
            picture,
        }
    }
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
        state: &DiscoveryState,
        room: &mut R,
        Cut { request, end }: Cut,
    ) -> Result<DiscoveryReport<R::Figures>, R::Error> {
        let current =
            if request == Some(DiscoveryRequest::StartDiscovery) && state.egg == Egg::Absent {
                self.placed()
            } else {
                state.clone()
            };
        let view = if end == CutEnd::Finished && Self::has_room_turn(&current) {
            Some(room.turn()?)
        } else {
            None
        };
        let unseen = match end {
            CutEnd::Finished => Publication::Empty,
            CutEnd::Unfinished => Publication::Unpublished,
        };
        let Some(RoomView { centre, scroll }) = view else {
            return Ok(DiscoveryReport::quiet(current, unseen));
        };
        let report = if request == Some(DiscoveryRequest::FinishDiscovery) {
            DiscoveryReport::quiet(DiscoveryState::dormant(), Publication::Empty)
        } else {
            current.finished(self, centre)
        };
        Ok(DiscoveryReport {
            picture: self.publish(&report.state, room, scroll),
            ..report
        })
    }

    #[must_use]
    pub const fn has_room_turn(state: &DiscoveryState) -> bool {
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
        match state.order {
            DiscoveryOrder::Hidden => Publication::Empty,
            DiscoveryOrder::SceneFirst | DiscoveryOrder::SamusFirst => {
                self.visible(state, room, scroll)
            }
        }
    }

    fn visible<R: DiscoveryRoom>(
        &self,
        state: &DiscoveryState,
        room: &mut R,
        scroll: Pair<i32>,
    ) -> Publication<R::Figures> {
        let encounter = PictureGroup::Encounter(self.drawings(state));
        let room_group = PictureGroup::Room(room.figures());
        let groups = if state.order == DiscoveryOrder::SceneFirst {
            [encounter, room_group]
        } else {
            [room_group, encounter]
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
}

impl DiscoveryState {
    fn finished<F>(mut self, encounter: &Encounter, samus: Pair<i32>) -> DiscoveryReport<F> {
        let FinishedFrame { reply, sounds } = self.finished_frame(encounter, samus);
        DiscoveryReport {
            state: self,
            sounds,
            reply,
            picture: Publication::Empty,
        }
    }

    fn finished_frame(&mut self, encounter: &Encounter, samus: Pair<i32>) -> FinishedFrame {
        let Encounter { scene, rules } = encounter;
        let EggAdvance { egg, turn } = egg::advance(self.egg, &scene.shell, rules, samus.x);
        self.egg = egg;
        let shown = match turn {
            EggTurn::Hatches(age) => Some(age),
            EggTurn::Unchanged | EggTurn::Opens => None,
        };
        let hatch = if shown == Some(scene.shell.scatter_at) {
            self.fragments = shell::scatter(&scene.fragments);
            Some(scene.hatch_sound)
        } else {
            None
        };
        self.fragments = shell::flying(&self.fragments, &scene.fragments, rules.floor_y);
        let release = if shown == Some(scene.shell.release_at) {
            HatchRelease::Released
        } else {
            HatchRelease::Inside
        };
        let call = self.advance_hatchling(release, samus, rules);
        let cry = self.finish_hatchling(call, encounter);
        let reply = if turn == EggTurn::Opens {
            DiscoveryReply::ReadyForPageThree
        } else {
            DiscoveryReply::Playing
        };
        FinishedFrame {
            reply,
            sounds: hatch.into_iter().chain(cry).collect(),
        }
    }

    fn finish_hatchling(
        &mut self,
        call: BabyCall,
        Encounter { scene, rules }: &Encounter,
    ) -> Option<EffectOffer> {
        let cry = match call {
            BabyCall::Silent => None,
            BabyCall::Cries => Some(scene.cry_sound),
            BabyCall::Sheds(anchor) => {
                self.droplets = slime::shed(&scene.droplets, anchor);
                Some(scene.cry_sound)
            }
        };
        self.baby = self.baby.map(|hatchling| Hatchling {
            pulse: pulse::advanced(hatchling.pulse, &scene.baby),
            ..hatchling
        });
        self.droplets = slime::falling(&self.droplets, scene, rules.floor_y);
        cry
    }
}

struct FinishedFrame {
    reply: DiscoveryReply,
    sounds: Vec<EffectOffer>,
}
