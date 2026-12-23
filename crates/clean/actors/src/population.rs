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

use crate::bosses::ridley::RidleyRun;
use crate::bosses::ridley::fight::picture::RoomLayerOrder;
use crate::bosses::ridley::outcome::CeresDefeat;
use crate::bosses::ridley::tail::TAIL_DAMAGE;
use crate::bosses::ridley::waking::RidleyContent;
use crate::colour::PaletteOwners;
use crate::door::DoorProgram;
use crate::population::contact::Her;
use crate::population::roster::{
    ActorAction, ActorTurn, ActorsFrame, DoorRules, FlybyRequests, FrameHit, FrameStart, HeadActor,
    HerPresence, PlacedWalls, RoomActor, ShownColours, StationActor, StationActors, StationTurn,
    WarningGlowUpdate,
};
use crate::population::rules::Rules;
use crate::population::supplementary::SupplementaryActors;
use crate::shaft::lights::{Lights, LightsInputs};
use crate::shaft::overlay::{OverlayProgram, OverlayTurn, turn_shaft_overlay};
use crate::slots::Slot;
use crate::vent::{VentContent, VentTurn};
use crate::warning::state::WarningState;

const PUFF_WORTH: u16 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulationScope {
    Room,
    RidleyFlyby,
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
    pub lights: Option<LightsInputs>,
    pub camera: Pair<Px>,
    pub contact: Option<Her>,
    pub view: Option<ShaftView>,
    pub drawn: u16,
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
    (actors, supplementary): (&StationActors, &SupplementaryActors),
    (start, scope): (&FrameStart, PopulationScope),
    mut inputs: TurnInputs<'_>,
    rules: &Rules,
) -> Option<PopulationFrame> {
    if start.presence == HerPresence::InPassage {
        inputs.contact = None;
    }
    let StationTurn {
        actors: updated_actors,
        frame: station,
    } = actors.take_turns(
        start,
        DoorRules {
            rules,
            program: inputs.door_program,
        },
        |at, actor, _, hit| {
            if hit.is_some() {
                inputs.contact = None;
            }
            actor_turn(at, actor, &inputs, rules)
        },
    )?;
    let overlay = station.overlay();
    let mut blocking = station.blocking.clone();
    let mut sound_offers = PopulationSoundOffers {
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
            sound_offers.picture.extend(picture_sound);
            sound_offers.late_room.extend(late_room_sound);
        }
    }
    let selected = match scope {
        PopulationScope::Room => {
            let turn = supplementary.turn(start.presence);
            blocking.extend(turn.blocking);
            sound_offers.turns.extend(turn.deferred);
            Some(turn.candidate)
        }
        PopulationScope::RidleyFlyby => None,
    };
    Some(PopulationFrame {
        actors: updated_actors,
        station,
        supplementary: selected,
        blocking,
        sound_offers,
        overlay,
    })
}

fn actor_turn(
    at: Slot,
    actor: &mut StationActor,
    inputs: &TurnInputs<'_>,
    rules: &Rules,
) -> Option<ActorTurn> {
    match actor {
        StationActor::Head(head) => head_turn(at, head, inputs, rules),
        StationActor::Room(RoomActor::Door(_)) => None,
        StationActor::Room(RoomActor::Vent(vent)) => {
            let touch = vent.run(
                inputs.camera,
                inputs.contact.as_ref(),
                (inputs.vent_content, rules),
            );
            Some(vent_turn(at, VentTurn::Unmounted { touch }))
        }
        StationActor::Room(RoomActor::MountedVent(mounted)) => {
            let participation = mounted.run(
                (inputs.camera, inputs.view?),
                inputs.contact.as_ref(),
                (inputs.vent_content, rules),
            );
            Some(vent_turn(at, VentTurn::Mounted(participation)))
        }
    }
}

fn head_turn(
    at: Slot,
    head: &mut HeadActor,
    inputs: &TurnInputs<'_>,
    rules: &Rules,
) -> Option<ActorTurn> {
    let turn = match head {
        HeadActor::Lights => overlay_turn(
            at,
            OverlayTurn {
                figure: None,
                lights: Some(Lights::step(inputs.lights?, rules)),
                burst: None,
                start_rotation: None,
            },
            inputs.drawn,
        ),
        HeadActor::Overlay(overlay) => {
            let out = turn_shaft_overlay(
                overlay,
                inputs.lights?,
                || inputs.drawn,
                (inputs.overlay_program, rules),
            );
            overlay_turn(at, out, inputs.drawn)
        }
        HeadActor::Ridley(ridley) => {
            let run = inputs.ridley?;
            *ridley = run.ridley;
            ridley_turn(at, run, inputs)
        }
        HeadActor::Warning { state, .. } => {
            let warning = inputs.warning?;
            *state = warning.state;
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
    };
    Some(turn)
}

fn ridley_turn(at: Slot, run: &RidleyRun, inputs: &TurnInputs<'_>) -> ActorTurn {
    let colours = run.colour_runs(inputs.ridley_content, inputs.owners);
    let (early_picture, picture_sound) = match run.baby_picture_sound() {
        Some((RoomLayerOrder::Before, cry)) => (Some(cry), None),
        Some((RoomLayerOrder::After, cry)) => (None, Some(cry)),
        None => (None, None),
    };
    ActorTurn {
        at,
        action: ActorAction::Ridley {
            shake: run.shake,
            sounds: run.sounds.iter().copied().chain(early_picture).collect(),
            picture_sound,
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
            .map(|(set, palette_run)| ShownColours::Ridley(set, palette_run))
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
