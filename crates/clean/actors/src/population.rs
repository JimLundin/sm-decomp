mod admission;
pub use admission::{ActorContent, ActorRestoreRefusal};
pub mod contact;
pub mod exchange;
pub mod inputs;
pub mod placing;
pub mod roster;
pub mod rules;
pub mod stage;
pub mod supplementary;

use sound::{EffectOffer, PopulationSoundOffers};
use types::ceres_shaft::ShaftView;
use types::{Hitbox, Pair, Px};

use crate::bosses::ridley::fight::picture::RoomLayerOrder;
use crate::bosses::ridley::outcome::CeresDefeat;
use crate::bosses::ridley::tail::TAIL_DAMAGE;
use crate::bosses::ridley::waking::RidleyContent;
use crate::bosses::ridley::{CeresRidley, PictureCry, RidleyRun};
use crate::colour::PaletteOwners;
use crate::door::DoorProgram;
use crate::population::contact::SamusTarget;
use crate::population::roster::{
    ActorAction, ActorTurn, ActorsFrame, DoorRules, FlybyRequests, FrameHit, FrameStart, HeadActor,
    PlacedWalls, RoomActor, SamusPresence, ShownColours, StationActor, StationActors, StationTurn,
    WarningGlowUpdate,
};
use crate::population::rules::Rules;
use crate::population::supplementary::{SupplementaryActors, SupplementaryTurn};
use crate::shaft::lights::{Lights, LightsInputs};
use crate::shaft::overlay::{OverlayModel, OverlayProgram, OverlayTurn, turn_shaft_overlay};
use crate::slots::Slot;
use crate::vent::{VentContent, VentSetup, VentSight, VentTurn};
use crate::warning::state::WarningState;

const PUFF_WORTH: u16 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulationScope {
    Room,
    RidleyFlyby,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopedFrameStart {
    pub start: FrameStart,
    pub scope: PopulationScope,
}

impl ScopedFrameStart {
    #[must_use]
    pub const fn room(start: FrameStart) -> Self {
        Self {
            start,
            scope: PopulationScope::Room,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TurnInputs<'a> {
    pub ridley: Option<&'a RidleyRun>,
    pub ridley_content: &'a RidleyContent,
    pub door_program: &'a DoorProgram,
    pub vent_content: &'a VentContent,
    pub overlay_program: &'a OverlayProgram,
    pub owners: PaletteOwners,
    pub warning: Option<WarningTurn>,
    pub lights: Option<LightsInputs<'a>>,
    pub camera: Pair<Px>,
    pub contact: Option<SamusTarget>,
    pub view: Option<ShaftView>,
    pub drawn: u16,
    pub rules: Rules,
}

#[derive(Clone, Copy, Debug)]
pub struct WarningTurn {
    pub state: WarningState,
    pub defeat: Option<CeresDefeat>,
    pub glow: WarningGlowUpdate,
    pub sound: Option<EffectOffer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationFrame {
    pub actors: StationActors,
    pub station: ActorsFrame,
    pub supplementary: Option<SupplementaryActors>,
    pub blocking: Vec<Hitbox>,
    pub sound_offers: PopulationSoundOffers,
    pub overlay: Option<OverlayTurn>,
}

#[must_use]
pub fn take_population_turn(
    actors: &StationActors,
    supplementary: &SupplementaryActors,
    ScopedFrameStart { start, scope }: ScopedFrameStart,
    inputs: TurnInputs<'_>,
) -> Option<PopulationFrame> {
    let turns = ActorTurns {
        inputs: &inputs,
        presence: start.presence,
    };
    let StationTurn {
        actors: updated_actors,
        frame: station,
    } = actors.take_turns(
        &start,
        DoorRules {
            rules: inputs.rules,
            program: inputs.door_program,
        },
        |at, actor, _, hit| turns.answer(at, actor, hit),
    )?;
    let overlay = station.overlay();
    let frame = PopulationFrame {
        actors: updated_actors,
        blocking: station.blocking.clone(),
        sound_offers: collect_sound_offers(&station),
        station,
        supplementary: None,
        overlay,
    };
    Some(match scope {
        PopulationScope::Room => frame.with_room_turn(supplementary.turn(start.presence)),
        PopulationScope::RidleyFlyby => frame,
    })
}

impl PopulationFrame {
    fn with_room_turn(self, turn: SupplementaryTurn) -> Self {
        let offers = self.sound_offers;
        Self {
            blocking: self.blocking.into_iter().chain(turn.blocking).collect(),
            sound_offers: PopulationSoundOffers {
                turns: offers.turns.into_iter().chain(turn.deferred).collect(),
                ..offers
            },
            supplementary: Some(turn.candidate),
            ..self
        }
    }
}

fn collect_sound_offers(station: &ActorsFrame) -> PopulationSoundOffers {
    let mut offers = PopulationSoundOffers {
        turns: station.sounds().collect(),
        ..PopulationSoundOffers::default()
    };
    for turn in &station.turns {
        if let ActorAction::Ridley {
            picture_sound,
            late_room_sound,
            ..
        } = turn.action
        {
            offers.picture.extend(picture_sound);
            offers.late_room.extend(late_room_sound);
        }
    }
    offers
}

struct ActorTurns<'a> {
    inputs: &'a TurnInputs<'a>,
    presence: SamusPresence,
}

impl ActorTurns<'_> {
    fn answer(
        &self,
        at: Slot,
        actor: &mut StationActor,
        hit: Option<FrameHit>,
    ) -> Option<ActorTurn> {
        let inputs = self.inputs;
        let contact = match (self.presence, hit) {
            (SamusPresence::InTheRoom, None) => inputs.contact.as_ref(),
            (SamusPresence::InPassage, _) | (SamusPresence::InTheRoom, Some(_)) => None,
        };
        let setup = VentSetup {
            content: inputs.vent_content,
            rules: inputs.rules,
        };
        match actor {
            StationActor::Head(head) => head.turn(at, inputs),
            StationActor::Room(RoomActor::Door(_)) => None,
            StationActor::Room(RoomActor::Vent(vent)) => {
                let touch = vent.run(inputs.camera, contact, setup);
                Some(vent_turn(at, VentTurn::Unmounted { touch }))
            }
            StationActor::Room(RoomActor::MountedVent(mounted)) => {
                let sight = VentSight {
                    camera: inputs.camera,
                    view: inputs.view?,
                };
                let participation = mounted.run(sight, contact, setup);
                Some(vent_turn(at, VentTurn::Mounted(participation)))
            }
        }
    }
}

impl HeadActor {
    fn turn(&mut self, at: Slot, inputs: &TurnInputs<'_>) -> Option<ActorTurn> {
        let turn = match self {
            Self::Lights => overlay_turn(
                at,
                OverlayTurn {
                    figure: None,
                    lights: Some(Lights::step(inputs.lights?, &inputs.rules)),
                    burst: None,
                    start_rotation: None,
                },
                inputs.drawn,
            ),
            Self::Overlay(overlay) => {
                let out = turn_shaft_overlay(
                    overlay,
                    inputs.lights?,
                    || inputs.drawn,
                    OverlayModel {
                        program: inputs.overlay_program,
                        rules: inputs.rules,
                    },
                );
                overlay_turn(at, out, inputs.drawn)
            }
            Self::Ridley(_) => {
                let run = inputs.ridley?;
                *self = Self::Ridley(run.ridley);
                ridley_turn(at, run, inputs)
            }
            Self::Warning { last, .. } => {
                let ridley = *last;
                self.warn(at, ridley, inputs.warning?)
            }
        };
        Some(turn)
    }

    fn warn(&mut self, at: Slot, last: CeresRidley, warning: WarningTurn) -> ActorTurn {
        *self = Self::Warning {
            state: warning.state,
            last,
        };
        warning_turn(at, warning)
    }
}

fn warning_turn(at: Slot, warning: WarningTurn) -> ActorTurn {
    ActorTurn {
        at,
        action: ActorAction::Warning {
            defeat: warning.defeat,
            sound: warning.sound,
        },
        colours: match warning.glow {
            WarningGlowUpdate::Keep => Vec::new(),
            WarningGlowUpdate::Publish => ::std::vec::Vec::from([ShownColours::Glow]),
        },
        hit: None,
    }
}

struct PictureCues {
    turn: Option<EffectOffer>,
    picture: Option<EffectOffer>,
}

impl PictureCues {
    const fn from_run(run: &RidleyRun) -> Self {
        match run.baby_picture_sound() {
            Some(PictureCry {
                order: RoomLayerOrder::Before,
                cry,
            }) => Self {
                turn: Some(cry),
                picture: None,
            },
            Some(PictureCry {
                order: RoomLayerOrder::After,
                cry,
            }) => Self {
                turn: None,
                picture: Some(cry),
            },
            None => Self {
                turn: None,
                picture: None,
            },
        }
    }
}

fn ridley_turn(at: Slot, run: &RidleyRun, inputs: &TurnInputs<'_>) -> ActorTurn {
    let colours = run.colour_runs(inputs.ridley_content, inputs.owners);
    let cues = PictureCues::from_run(run);
    ActorTurn {
        at,
        action: ActorAction::Ridley {
            shake: run.shake,
            sounds: run.sounds.iter().copied().chain(cues.turn).collect(),
            picture_sound: cues.picture,
            late_room_sound: run.getaway.and_then(|getaway| getaway.sound),
            stage: run.getaway.and_then(|getaway| getaway.stage),
            placed: run.backdrop.map(|backdrop| PlacedWalls {
                left: backdrop.left_wall.door,
                right: backdrop.right_wall.door,
            }),
            flyby: run.getaway.map(|getaway| FlybyRequests {
                push: getaway.push,
                shake: getaway.quake,
                body_colours: getaway.view.colour_update(),
            }),
        },
        hit: run.hit.map(|hit| FrameHit {
            hit,
            worth: TAIL_DAMAGE,
            by: at,
        }),
        colours: colours
            .into_iter()
            .map(|laid| ShownColours::Ridley(laid.set, laid.run))
            .collect(),
    }
}

fn overlay_turn(at: Slot, overlay: OverlayTurn, drawn: u16) -> ActorTurn {
    let beacon = overlay.lights.and_then(|lights| lights.beacon);
    ActorTurn {
        colours: beacon.map(|_| ShownColours::Beacon).into_iter().collect(),
        ..ActorTurn::new(
            at,
            ActorAction::Overlay {
                turn: overlay,
                drew: overlay.burst.map(|_| drawn),
            },
        )
    }
}

fn vent_turn(at: Slot, vent: VentTurn) -> ActorTurn {
    ActorTurn {
        hit: vent.touch().map(|hit| FrameHit {
            hit,
            worth: PUFF_WORTH,
            by: at,
        }),
        ..ActorTurn::new(at, ActorAction::Vent(vent))
    }
}
