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
    ActorTurn, ActorsFrame, FlybyRequests, FrameHit, FrameStart, HeadActor, HerPresence,
    PlacedWalls, RoomActor, ShownColours, StationActor, StationActors, WarningGlowUpdate,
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
    let (actors, station) =
        actors.take_turns(start, (rules, inputs.door_program), |at, actor, _, hit| {
            if hit.is_some() {
                inputs.contact = None;
            }
            actor_turn(at, actor, &inputs, rules)
        })?;
    let overlay = station.turns.iter().find_map(|turn| turn.overlay);
    let mut blocking = station.blocking.clone();
    let mut sounds = station.sounds().collect::<Vec<_>>();
    let supplementary = match scope {
        PopulationScope::Room => {
            let turn = supplementary.turn(start.presence);
            blocking.extend(turn.blocking);
            sounds.extend(turn.deferred);
            Some(turn.candidate)
        }
        PopulationScope::RidleyFlyby => None,
    };
    Some(PopulationFrame {
        actors,
        supplementary,
        blocking,
        sound_offers: PopulationSoundOffers {
            turns: sounds,
            picture: station
                .turns
                .iter()
                .filter_map(|turn| turn.picture_sound)
                .collect(),
            late_room: station
                .turns
                .iter()
                .filter_map(|turn| turn.late_room_sound)
                .collect(),
        },
        overlay,
        station,
    })
}

fn actor_turn(
    at: Slot,
    actor: &mut StationActor,
    inputs: &TurnInputs<'_>,
    rules: &Rules,
) -> Option<ActorTurn> {
    let turn = match actor {
        StationActor::Head(head) => head_turn(at, head, inputs, rules)?,
        StationActor::Room(RoomActor::Door(_)) => return None,
        StationActor::Room(RoomActor::Vent(vent)) => {
            let touch = vent.run(
                inputs.camera,
                inputs.contact.as_ref(),
                (inputs.vent_content, rules),
            );
            vent_turn(at, VentTurn::Unmounted { touch })
        }
        StationActor::Room(RoomActor::MountedVent(mounted)) => {
            let participation = mounted.run(
                (inputs.camera, inputs.view?),
                inputs.contact.as_ref(),
                (inputs.vent_content, rules),
            );
            vent_turn(at, VentTurn::Mounted(participation))
        }
    };
    Some(turn)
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
                defeat: warning.defeat,
                sounds: warning.sound.into_iter().collect(),
                colours: match warning.glow {
                    WarningGlowUpdate::Keep => Vec::new(),
                    WarningGlowUpdate::Publish => vec![ShownColours::Glow],
                },
                ..ActorTurn::quiet(at)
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
        shake: run.shake,
        sounds: run.sounds.iter().copied().chain(early_picture).collect(),
        picture_sound,
        late_room_sound: run.getaway.and_then(|getaway| getaway.sound),
        hit: run.hit.map(|hit| FrameHit {
            hit,
            worth: TAIL_DAMAGE,
            by: at,
        }),
        stage: run.getaway.and_then(|getaway| getaway.stage),
        placed: run.backdrop.map(|backdrop| PlacedWalls {
            left: backdrop.left_wall.door,
            right: backdrop.right_wall.door,
        }),
        colours: colours
            .into_iter()
            .map(|(set, run)| ShownColours::Ridley(set, run))
            .collect(),
        flyby: run.getaway.map(|getaway| FlybyRequests {
            push: getaway.push,
            shake: getaway.quake,
            body_colours: getaway.view.colour_update(),
        }),
        ..ActorTurn::quiet(at)
    }
}

fn overlay_turn(at: Slot, overlay: OverlayTurn, drawn: u16) -> ActorTurn {
    let beacon = overlay.lights.and_then(|lights| lights.beacon);
    ActorTurn {
        drew: overlay.burst.map(|_| drawn),
        sounds: overlay.burst.map(|burst| burst.sound).into_iter().collect(),
        colours: beacon.map(|_| ShownColours::Beacon).into_iter().collect(),
        overlay: Some(overlay),
        ..ActorTurn::quiet(at)
    }
}

fn vent_turn(at: Slot, vent: VentTurn) -> ActorTurn {
    ActorTurn {
        hit: vent.touch().map(|hit| FrameHit {
            hit,
            worth: PUFF_WORTH,
            by: at,
        }),
        vent: Some(vent),
        ..ActorTurn::quiet(at)
    }
}
