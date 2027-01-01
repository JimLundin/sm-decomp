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
pub struct Policy {
    name: Option<String>,
}

impl Policy {
    pub fn admit(name: Option<&str>) -> Result<Self, Fault> {
        let policy = requested(name)?;
        Ok(Self {
            name: name
                .filter(|_| policy != DoorParticipationPolicy::default())
                .map(str::to_owned),
        })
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
                let record = Saved::capture(&actors, admitted.clone(), pending_aim)?;
                let _ = station.contacts.insert(record);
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
    validate_roster(station)?;
    let doors = DoorRules {
        rules: rules.ceres,
        program: &content.door_program,
    };
    let participation = requested(policy.name.as_deref())?;
    let contact = ContactPopulation::new(
        station.actors.clone(),
        Some(participation),
        doors,
        |slot, radius| configuration(slot.ordinal(), DoorState::placed(radius), saved),
    )
    .map_err(|reason| refused(Refusal::Population(reason)))?;
    if let Some(held) = saved {
        held.check(policy, &contact)?;
    }
    Ok(contact)
}

fn validate_roster(station: &station::State) -> Result<(), Fault> {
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
    Ok(())
}

fn configuration(slot: u8, initial: DoorState, saved: Option<&Saved>) -> Configuration {
    let state = match saved.and_then(|held| held.doors.iter().find(|entry| entry.slot == slot)) {
        None => initial,
        Some(counter) => DoorState {
            protection: collision::ProtectionFrames(counter.remaining),
            ..initial
        },
    };
    Configuration {
        state,
        response: Response::SingleBox,
    }
}

fn counter(
    population: &ContactPopulation<'_>,
    record: actors::population::participation::DoorRecord,
) -> Option<Result<Counter, Fault>> {
    let Some(StationActor::Room(RoomActor::Door(door))) = population.actors().get(record.slot)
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
}

fn counters(population: &ContactPopulation<'_>) -> Result<Vec<Counter>, Fault> {
    population
        .states()
        .filter_map(|record| counter(population, record))
        .collect()
}

#[cfg(test)]
impl Counter {
    const fn protect(&mut self) {
        self.remaining = 1;
    }
}

impl Saved {
    #[cfg(test)]
    pub(in crate::production) fn protect_first(&mut self) {
        self.doors.first_mut().unwrap().protect();
    }

    fn check(&self, policy: &Policy, contact: &ContactPopulation<'_>) -> Result<(), Fault> {
        if self.policy != *policy {
            return Err(refused(Refusal::Policy(
                DoorParticipationRefusal::DoorParticipationMismatch,
            )));
        }
        if self.doors != counters(contact)? {
            return Err(refused(Refusal::MissingRecord));
        }
        Ok(())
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
pub enum Permissions {
    Supplied(collision::ContactFacts),
    PlacedDoors {
        interactions: collision::Interactions,
        samus_time: collision::ContactTime,
        enemies_time: collision::ContactTime,
    },
}

impl Permissions {
    fn resolve(
        self,
        state: &played::State,
        content: &played::Content,
    ) -> Result<collision::ContactFacts, Fault> {
        match self {
            Self::Supplied(facts) => Ok(facts),
            Self::PlacedDoors {
                interactions,
                samus_time,
                enemies_time,
            } => Ok(collision::ContactFacts {
                actor_updates: placed_updates(state, content)?,
                interactions,
                samus_time,
                enemies_time,
            }),
        }
    }
}

fn placed_updates(
    state: &played::State,
    content: &played::Content,
) -> Result<collision::ActorUpdates, Fault> {
    let plan = content
        .loader
        .version_plan(state.passage.room.destination())
        .map_err(Fault::RoomLoad)?;
    let placed = &plan.population;
    let actors = &state.station.actors;
    if !placed.is_empty()
        && placed.len() == actors.occupied().count()
        && actors
            .occupied()
            .all(|entry| match placed.get(entry.slot.index()) {
                Some(expected) => is_placed_door(entry.occupant, expected),
                None => false,
            })
    {
        Ok(collision::ActorUpdates::Enabled)
    } else {
        Err(refused(Refusal::UnsupportedPopulation))
    }
}

fn is_placed_door(actor: &StationActor, expected: &actors::PopulationEntry) -> bool {
    let StationActor::Room(RoomActor::Door(door)) = actor else {
        return false;
    };
    let actors::ActorFamily::Door(side) = expected.family else {
        return false;
    };
    door.variant == actors::door::DoorVariant::ordinary(side) && door.position == expected.place
}

#[derive(Clone, Copy, Debug)]
pub struct Cut<'a> {
    pub room: RoomCut<'a>,
    pub permissions: Permissions,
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
    report: schedule::Report,
    events: Vec<projectiles::Event>,
}

pub(in crate::production) const fn check_turn(
    station: &station::State,
    turn: play::RoomTurn,
    work: Option<&Work<'_>>,
) -> Result<(), Fault> {
    match (&station.contacts, work, turn) {
        (None, None, _) | (Some(_), Some(_), play::RoomTurn::Play) => Ok(()),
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
        report: schedule::Report::default(),
        events: Vec::new(),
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
    work.install(world, output)
}

impl Work<'_> {
    fn install(
        mut self,
        world: &mut crate::State<OpeningMusicState>,
        output: RoomOutput,
    ) -> Result<SceneOutputs, ProductionFault> {
        let Some(crate::ModeState::Played(state)) = &mut world.mode else {
            return Err(ProductionFault::WrongScope);
        };
        let saved = self.report.next.ok_or(ProductionFault::WrongScope)?;
        self.weapons.publish_aim(
            output
                .room
                .movement
                .as_ref()
                .and_then(|motion| motion.pending_aim),
        );
        let _ = state.station.contacts.insert(Saved {
            pending_aim: self.weapons.pending_aim,
            ..saved
        });
        let _ = world.projectiles.insert(Box::new(self.weapons.shots));
        Ok(SceneOutputs::DoorContacts(Box::new(Output {
            room: output,
            events: self.events,
            visits: self.report.visits,
        })))
    }
}
