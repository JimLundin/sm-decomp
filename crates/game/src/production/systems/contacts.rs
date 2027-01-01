use super::{Rules, SceneOutputs, played};
use crate::content::encounter::Sources;
use crate::production::{
    AdmissionFault, ProductionFault, RoomCut, RoomOutput, room_admission,
    weapons::{BeamSetup, QuietBeamWorld},
};
use actors::population::{
    participation::{Bypass, Configuration, ContactPopulation, DoorState, Response},
    roster::{DoorRules, RoomActor, StationActor},
};
use actors::{DoorParticipationPolicy, DoorParticipationRefusal};
use flow::modes::OpeningMusicState;
use played::{Fault, station};
use serde::{Deserialize, Serialize};
use types::weapons::FiringDirection;

mod schedule;
pub(in crate::production) use schedule::{ControlsTurn, Turn, Visit, schedule};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    UnsupportedPopulation,
    MissingRecord,
    MissingVisit,
    InvalidWeapon,
    UnsupportedPower,
    WeaponOpportunity(play::WeaponRefusal),
    WrongTurn,
    Policy(DoorParticipationRefusal),
    Population(actors::population::participation::Refusal),
}

const fn refused(reason: Refusal) -> Fault {
    Fault::DoorContacts(reason)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policy(Option<String>);

impl Policy {
    pub fn admit(name: Option<&str>) -> Result<Self, Fault> {
        let policy = requested(name)?;
        Ok(Self(
            name.filter(|_| policy != DoorParticipationPolicy::default())
                .map(str::to_owned),
        ))
    }
}

fn requested(name: Option<&str>) -> Result<DoorParticipationPolicy, Fault> {
    DoorParticipationPolicy::admit(name).map_err(|cause| refused(Refusal::Policy(cause)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Counter {
    slot: u8,
    variant: actors::door::DoorVariant,
    position: types::Pair<types::Px>,
    remaining: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    policy: Policy,
    doors: Vec<Counter>,
    pub pending_aim: Option<FiringDirection>,
}

#[derive(Clone, Copy, Debug)]
pub enum Admission<'a> {
    Placed {
        policy: Option<&'a str>,
        pending_aim: Option<FiringDirection>,
    },
    Resume {
        policy: Option<&'a str>,
    },
}

impl Admission<'_> {
    pub(in crate::production) fn apply(
        self,
        room: &mut played::State,
        content: &played::Content,
        rules: &played::Rules,
    ) -> Result<Policy, AdmissionFault> {
        self.setup(room, content, rules)
            .map_err(AdmissionFault::Played)
    }

    fn setup(
        self,
        room: &mut played::State,
        content: &played::Content,
        rules: &played::Rules,
    ) -> Result<Policy, Fault> {
        let station = &mut room.station;
        match (self, &station.contacts) {
            (
                Self::Placed {
                    policy,
                    pending_aim,
                },
                None,
            ) => {
                let admitted = Policy::admit(policy)?;
                let actors = population(station, Sources { content, rules }, &admitted)?;
                station.contacts = Some(Saved::capture(&actors, admitted.clone(), pending_aim)?);
                Ok(admitted)
            }
            (Self::Resume { policy }, Some(_)) => Policy::admit(policy),
            _ => Err(refused(Refusal::MissingRecord)),
        }
    }
}

fn population<'a>(
    station: &station::State,
    Sources { content, rules }: Sources<'a>,
    policy: &Policy,
) -> Result<ContactPopulation<'a>, Fault> {
    let saved = station.contacts.as_ref();
    if station.supplementary.occupants().next().is_some()
        || station.escape_shaft.is_some()
        || station.actors.doors().next().is_none()
        || !station
            .actors
            .occupied()
            .all(|entry| matches!(entry.occupant, StationActor::Room(RoomActor::Door(_))))
    {
        return Err(refused(Refusal::UnsupportedPopulation));
    }
    let participation = requested(policy.0.as_deref())?;
    let doors = DoorRules {
        rules: rules.ceres,
        program: &content.door_program,
    };
    let contact = ContactPopulation::new(
        station.actors.clone(),
        Some(participation),
        doors,
        |slot, radius| {
            let mut state = DoorState::placed(radius);
            if let Some(counter) =
                saved.and_then(|held| held.doors.iter().find(|entry| entry.slot == slot.ordinal()))
            {
                state.protection = collision::ProtectionFrames(counter.remaining);
            }
            Configuration {
                state,
                response: Response::SingleBox,
            }
        },
    )
    .map_err(|reason| refused(Refusal::Population(reason)))?;
    if let Some(held) = saved {
        if held.policy != *policy {
            return Err(refused(Refusal::Policy(
                DoorParticipationRefusal::DoorParticipationMismatch,
            )));
        }
        if held.doors != counters(&contact)? {
            return Err(refused(Refusal::MissingRecord));
        }
    }
    Ok(contact)
}

fn counters(population: &ContactPopulation<'_>) -> Result<Vec<Counter>, Fault> {
    population
        .states()
        .filter_map(|record| {
            let Some(StationActor::Room(RoomActor::Door(door))) =
                population.actors().get(record.slot)
            else {
                return Some(Err(refused(Refusal::MissingRecord)));
            };
            if door.kind() == actors::door::DoorKind::GetawayWall {
                return None;
            }
            Some(Ok(Counter {
                slot: record.slot.ordinal(),
                variant: door.variant,
                position: door.position,
                remaining: record.state.protection.0,
            }))
        })
        .collect()
}

impl Saved {
    #[cfg(test)]
    pub(in crate::production) fn protect_first(&mut self) {
        self.doors.first_mut().unwrap().remaining = 1;
    }

    fn capture(
        population: &ContactPopulation<'_>,
        policy: Policy,
        pending_aim: Option<FiringDirection>,
    ) -> Result<Self, Fault> {
        Ok(Self {
            policy,
            doors: counters(population)?,
            pending_aim,
        })
    }
}

pub(super) fn validate(
    world: &crate::State<OpeningMusicState>,
    room: &played::State,
    content: &played::Content,
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    let station = &room.station;
    match (&station.contacts, &rules.door_contacts) {
        (None, None) => Ok(()),
        (Some(_), Some(policy)) if world.projectiles.is_some() => {
            let sources = Sources {
                content,
                rules: rules.played.as_ref().ok_or(AdmissionFault::WrongScope)?,
            };
            let _ = population(station, sources, policy).map_err(AdmissionFault::Played)?;
            Ok(())
        }
        _ => Err(AdmissionFault::Played(refused(Refusal::MissingRecord))),
    }
}

pub struct Beam {
    pub power: Box<crate::weapons_projectiles_bridge::PowerContent>,
    pub rules: projectiles::Rules,
}

#[derive(Clone, Copy, Debug)]
pub struct Cut<'a> {
    pub room: RoomCut<'a>,
    pub permissions: collision::ContactFacts,
    pub bypass: Bypass,
    pub weapon: &'a projectiles::UpdateInput,
    pub power: Power,
    pub terrain: &'a QuietBeamWorld,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub room: RoomOutput,
    pub visits: Vec<actors::DoorContactReceipt>,
    pub events: Vec<projectiles::Event>,
}

#[derive(Clone, Copy, Debug)]
pub struct Power {
    pub pose: projectiles::PowerPose,
    pub active_beams: types::Set<types::Beam>,
    pub charge: u16,
    pub hyper: projectiles::EquipmentActivity,
    pub grapple: projectiles::EquipmentActivity,
}

pub(in crate::production) struct Work<'a> {
    setup: BeamSetup<'a>,
    input: Cut<'a>,
    weapons: play::RunningWeapons,
    visits: Vec<actors::DoorContactReceipt>,
    events: Vec<projectiles::Event>,
    next: Option<Saved>,
}

pub(in crate::production) fn check_turn(
    station: &station::State,
    turn: play::RoomTurn,
    work: Option<&Work<'_>>,
) -> Result<(), Fault> {
    match (&station.contacts, work) {
        (None, None) => Ok(()),
        (Some(_), Some(_)) if turn == play::RoomTurn::Play => Ok(()),
        _ => Err(refused(Refusal::WrongTurn)),
    }
}

pub(super) fn advance(
    frame: &mut super::FrameWork<'_>,
    room: &played::Content,
    input: Cut<'_>,
) -> Result<SceneOutputs, ProductionFault> {
    let world = &mut *frame.world;
    let rules = frame.rules;
    let Some(super::ProjectileContent::Ordinary(power)) = &frame.content.projectiles else {
        return Err(ProductionFault::WrongScope);
    };
    let shots = world
        .projectiles
        .take()
        .ok_or(ProductionFault::WrongScope)?;
    let mut work = Work {
        setup: BeamSetup {
            content: power,
            rules: rules.projectiles,
        },
        input,
        weapons: play::RunningWeapons {
            shots: *shots,
            pending_aim: None,
        },
        visits: Vec::new(),
        events: Vec::new(),
        next: None,
    };
    let output = room_admission::advance_room(
        world,
        input.room,
        Sources {
            content: room,
            rules: rules.played.as_ref().ok_or(ProductionFault::WrongScope)?,
        },
        Some(&mut work),
    )?;
    let Some(crate::ModeState::Played(state)) = &mut world.mode else {
        return Err(ProductionFault::WrongScope);
    };
    let mut saved = work.next.ok_or(ProductionFault::WrongScope)?;
    work.weapons.publish_aim(
        output
            .room
            .movement
            .as_ref()
            .and_then(|motion| motion.pending_aim),
    );
    saved.pending_aim = work.weapons.pending_aim;
    state.station.contacts = Some(saved);
    world.projectiles = Some(Box::new(work.weapons.shots));
    Ok(SceneOutputs::DoorContacts(Box::new(Output {
        room: output,
        events: work.events,
        visits: work.visits,
    })))
}
