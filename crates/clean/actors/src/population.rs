mod admission;
pub mod encounter;
pub use admission::{ActorContent, ActorRestoreRefusal};
pub mod contact;
pub mod exchange;
mod head;
pub use head::{HeadInputs, HeadReport, PopulationRefusal, WarningVisit, run_ridley};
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
use crate::bosses::ridley::tail::TAIL_DAMAGE;
use crate::bosses::ridley::waking::RidleyContent;
use crate::bosses::ridley::{PictureCry, RidleyFrame, RidleyRun, RidleySetup};
use crate::colour::PaletteOwners;
use crate::door::DoorProgram;
use crate::population::contact::SamusTarget;
use crate::population::roster::{
    ActorAction, ActorTurn, ActorVisit, ActorsFrame, DoorRules, FlybyRequests, FrameHit,
    FrameStart, HeadActor, PlacedWalls, RoomActor, SamusPresence, ScheduledActors, ShownColours,
    StationActors, StationTurn,
};
use crate::population::rules::Rules;
use crate::population::supplementary::{SupplementaryActors, SupplementaryTurn};
use crate::shaft::lights::{Lights, LightsInputs};
use crate::shaft::overlay::{OverlayModel, OverlayProgram, OverlayTurn, turn_shaft_overlay};
use crate::slots::Slot;
use crate::vent::{VentContent, VentSetup, VentSight, VentTurn};
use crate::warning::WarningEffects;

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

#[derive(Clone, Copy)]
pub struct TurnInputs<'a, T> {
    pub head: HeadInputs,
    pub ridley_content: &'a RidleyContent,
    pub door_program: &'a DoorProgram,
    pub vent_content: &'a VentContent,
    pub overlay_program: &'a OverlayProgram,
    pub owners: PaletteOwners,
    pub warning: Option<WarningVisit<'a, T>>,
    pub lights: Option<LightsInputs<'a>>,
    pub camera: Pair<Px>,
    pub contact: Option<SamusTarget>,
    pub view: Option<ShaftView>,
    pub drawn: u16,
    pub rules: Rules,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PopulationTurn<'a, T> {
    pub frame: PopulationFrame,
    pub head: Option<HeadReport<'a, T>>,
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

pub fn take_population_turn<'a, T>(
    actors: ScheduledActors,
    supplementary: &SupplementaryActors,
    frame: ScopedFrameStart,
    inputs: &'a TurnInputs<'a, T>,
) -> Result<PopulationTurn<'a, T>, PopulationRefusal> {
    let turns = ActorTurns {
        inputs,
        replacement: Replacement::Reference,
        presence: frame.start.presence,
        report: None,
    };
    turns.population_turn(actors, *supplementary, frame)
}

impl<'a, T> ActorTurns<'_, 'a, T> {
    fn population_turn(
        mut self,
        actors: ScheduledActors,
        supplementary: SupplementaryActors,
        ScopedFrameStart { start, scope }: ScopedFrameStart,
    ) -> Result<PopulationTurn<'a, T>, PopulationRefusal> {
        let StationTurn {
            actors: updated_actors,
            frame: station,
        } = self.run(actors, &start)?;
        let overlay = station.overlay();
        let station_frame = PopulationFrame {
            actors: updated_actors,
            blocking: station.blocking.clone(),
            sound_offers: collect_sound_offers(&station),
            station,
            supplementary: None,
            overlay,
        };
        let frame = match scope {
            PopulationScope::Room => {
                station_frame.with_room_turn(supplementary.turn(start.presence))
            }
            PopulationScope::RidleyFlyby => station_frame,
        };
        Ok(PopulationTurn {
            frame,
            head: self.report,
        })
    }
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

enum Replacement<'a, T> {
    Reference,
    Waiting,
    Selected {
        content: &'a crate::warning::picture::WarningContent<'a, T>,
        rules: crate::warning::WarningRules,
    },
}

impl<'a, T> Replacement<'a, T> {
    fn step(
        &self,
        visit: &WarningVisit<'a, T>,
        state: &mut crate::warning::state::WarningState,
        finished: inputs::GameFrames,
    ) -> WarningEffects<'a, T> {
        let inputs = visit.inputs(finished);
        match self {
            Self::Selected { content, rules } => {
                crate::warning::step_with_rules(state, inputs, content, *rules)
            }
            Self::Reference | Self::Waiting => crate::warning::step_with_rules(
                state,
                inputs,
                visit.content,
                crate::warning::WarningRules::REFERENCE,
            ),
        }
    }
}
struct ActorTurns<'i, 'a, T> {
    replacement: Replacement<'a, T>,
    inputs: &'i TurnInputs<'a, T>,
    presence: SamusPresence,
    report: Option<HeadReport<'a, T>>,
}

impl<T> ActorTurns<'_, '_, T> {
    fn run(
        &mut self,
        actors: ScheduledActors,
        start: &FrameStart,
    ) -> Result<StationTurn, PopulationRefusal> {
        let doors = DoorRules {
            rules: self.inputs.rules,
            program: self.inputs.door_program,
        };
        actors.run(start, doors, |at, visit| match visit {
            ActorVisit::Head { actor, random } => self.head(at, actor, random),
            ActorVisit::Room { actor, hit } => {
                self.room(at, actor, hit).ok_or(PopulationRefusal::Station)
            }
        })
    }

    fn room(&self, at: Slot, actor: &mut RoomActor, hit: Option<FrameHit>) -> Option<ActorTurn> {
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
            RoomActor::Door(_) => None,
            RoomActor::Vent(vent) => {
                let touch = vent.run(inputs.camera, contact, setup);
                Some(vent_turn(at, VentTurn::Unmounted { touch }))
            }
            RoomActor::MountedVent(mounted) => {
                let sight = VentSight {
                    camera: inputs.camera,
                    view: inputs.view?,
                };
                let participation = mounted.run(sight, contact, setup);
                Some(vent_turn(at, VentTurn::Mounted(participation)))
            }
        }
    }

    fn ridley(
        &mut self,
        at: Slot,
        ridley: &mut crate::bosses::ridley::CeresRidley,
        random: u16,
    ) -> Result<ActorTurn, PopulationRefusal> {
        if matches!(self.replacement, Replacement::Waiting) {
            return Ok(waiting_turn(at));
        }
        let run = ridley.run_in_slot(self.inputs, random)?;
        let turn = ridley_turn(at, &run, self.inputs);
        self.report = Some(HeadReport::Ridley(Box::new(run)));
        Ok(turn)
    }

    fn head(
        &mut self,
        at: Slot,
        actor: &mut HeadActor,
        random: u16,
    ) -> Result<ActorTurn, PopulationRefusal> {
        let inputs = self.inputs;
        let turn = match actor {
            HeadActor::Lights => inputs.lights_turn(at)?,
            HeadActor::Overlay(overlay) => inputs.overlay_turn(at, overlay)?,
            HeadActor::Ridley(ridley) => self.ridley(at, ridley, random)?,
            HeadActor::Warning { state, .. } => {
                let visit = inputs.warning.as_ref().ok_or(PopulationRefusal::Warning)?;
                let effects = self.replacement.step(visit, state, inputs.head.finished);
                let turn = warning_turn(at, &effects);
                self.report = Some(HeadReport::Warning {
                    state: *state,
                    effects: Box::new(effects),
                });
                turn
            }
        };
        Ok(turn)
    }
}

const fn waiting_turn(at: Slot) -> ActorTurn {
    ActorTurn::new(
        at,
        ActorAction::Ridley {
            shake: None,
            stage: None,
            placed: None,
            flyby: None,
            sounds: Vec::new(),
            picture_sound: None,
            late_room_sound: None,
        },
    )
}
impl<T> TurnInputs<'_, T> {
    fn lights_turn(&self, at: Slot) -> Result<ActorTurn, PopulationRefusal> {
        let lights = self.lights.ok_or(PopulationRefusal::Station)?;
        let out = OverlayTurn {
            figure: None,
            lights: Some(Lights::step(lights, &self.rules)),
            burst: None,
            start_rotation: None,
        };
        Ok(overlay_turn(at, out, self.drawn))
    }

    fn overlay_turn(
        &self,
        at: Slot,
        overlay: &mut crate::shaft::overlay::ShaftOverlay,
    ) -> Result<ActorTurn, PopulationRefusal> {
        let out = turn_shaft_overlay(
            overlay,
            self.lights.ok_or(PopulationRefusal::Station)?,
            || self.drawn,
            OverlayModel {
                program: self.overlay_program,
                rules: self.rules,
            },
        );
        Ok(overlay_turn(at, out, self.drawn))
    }
}

impl crate::bosses::ridley::CeresRidley {
    fn run_in_slot<T>(
        &mut self,
        inputs: &TurnInputs<'_, T>,
        random: u16,
    ) -> Result<RidleyRun, PopulationRefusal> {
        let frame = RidleyFrame {
            random,
            samus: inputs.contact,
            fight: inputs.head.fight,
            passage: inputs.head.passage,
            finished: inputs.head.finished,
            picture: inputs.head.picture,
        };
        let setup = RidleySetup {
            content: inputs.ridley_content,
            rules: inputs.rules,
            door_program: inputs.door_program,
        };
        let run = run_ridley(*self, frame, setup)?;
        *self = run.ridley;
        Ok(run)
    }
}

fn warning_turn<T>(at: Slot, effects: &WarningEffects<'_, T>) -> ActorTurn {
    let glow = effects.picture.glow.is_some() || !effects.picture.colours.is_empty();
    ActorTurn {
        at,
        action: ActorAction::Warning {
            defeat: effects.activation.map(|activation| activation.defeat),
            sound: effects.stroke,
        },
        colours: if glow {
            ::std::vec::Vec::from([ShownColours::Glow])
        } else {
            Vec::new()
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

fn ridley_turn<T>(at: Slot, run: &RidleyRun, inputs: &TurnInputs<'_, T>) -> ActorTurn {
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
pub mod participation;
