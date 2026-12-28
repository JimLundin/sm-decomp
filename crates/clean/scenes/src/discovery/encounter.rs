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
    pub sounds: Vec<EffectOffer>,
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
        if let Some(position) = placed {
            *state = position;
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
        let reply = if request == Some(DiscoveryRequest::FinishDiscovery) {
            *state = DiscoveryState::dormant();
            DiscoveryReply::Playing
        } else {
            state.finished_frame(self, centre, &mut report.sounds)
        };
        Ok(DiscoveryReport {
            reply,
            picture: self.publish(state, room, scroll),
            ..report
        })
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
        let Some(encounter_first) = (match state.order {
            DiscoveryOrder::Hidden => None,
            DiscoveryOrder::SceneFirst => Some(true),
            DiscoveryOrder::SamusFirst => Some(false),
        }) else {
            return Publication::Empty;
        };
        let encounter = PictureGroup::Encounter(self.drawings(state));
        let room_group = PictureGroup::Room(room.figures());
        let groups = if encounter_first {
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
    fn finished_frame(
        &mut self,
        encounter: &Encounter,
        samus: Pair<i32>,
        sounds: &mut Vec<EffectOffer>,
    ) -> DiscoveryReply {
        let Encounter { scene, rules } = encounter;
        let EggAdvance { egg, turn } = egg::advance(self.egg, &scene.shell, rules, samus.x);
        self.egg = egg;
        let shown = match turn {
            EggTurn::Hatches(age) => Some(age),
            EggTurn::Unchanged | EggTurn::Opens => None,
        };
        if shown == Some(scene.shell.scatter_at) {
            self.fragments = shell::scatter(&scene.fragments);
            sounds.push(scene.hatch_sound);
        }
        shell::fly(&mut self.fragments, &scene.fragments, rules.floor_y);
        let release = if shown == Some(scene.shell.release_at) {
            HatchRelease::Released
        } else {
            HatchRelease::Inside
        };
        let call = self.advance_hatchling(release, samus, rules);
        self.finish_hatchling(call, encounter, sounds);
        if turn == EggTurn::Opens {
            DiscoveryReply::ReadyForPageThree
        } else {
            DiscoveryReply::Playing
        }
    }

    fn finish_hatchling(
        &mut self,
        call: BabyCall,
        Encounter { scene, rules }: &Encounter,
        sounds: &mut Vec<EffectOffer>,
    ) {
        match call {
            BabyCall::Silent => {}
            BabyCall::Cries => sounds.push(scene.cry_sound),
            BabyCall::Sheds(anchor) => {
                self.droplets = slime::shed(&scene.droplets, anchor);
                sounds.push(scene.cry_sound);
            }
        }
        self.baby = self.baby.map(|hatchling| Hatchling {
            pulse: pulse::advanced(hatchling.pulse, &scene.baby),
            ..hatchling
        });
        slime::fall(&mut self.droplets, scene, rules.floor_y);
    }
}
