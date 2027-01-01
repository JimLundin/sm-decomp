use super::head::PopulationRefusal;
use super::roster::{
    ActorTurn, ActorsFrame, DoorRules, FrameStart, RoomActor, ScheduledActors, StationActor,
    StationActors,
};
use crate::slots::{Occupied, Slot};
use collision::{
    ActorUpdates, ContactConditions, ContactTime, DoorContact, Interactions, ProcessingMembership,
    ProtectionFrames,
};
use types::{Pair, Parts, Position, Px, Radius};

use super::roster::TurnParticipation;
use crate::clock::in_window;
use crate::door::CeresDoor;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum DoorParticipationPolicy {
    #[default]
    ProcessOffScreen,
    ViewportOnly,
}

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
pub enum Bypass {
    #[default]
    None,
    Room,
    Frozen,
    RoomAndFrozen,
}

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
pub enum Occupancy {
    #[default]
    Eligible,
    Vacant,
    Removed,
    RespawnReserved,
}

#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub centre: Pair<Px>,
    pub camera: Pair<Px>,
    pub width: Px,
}

impl Window {
    #[must_use]
    pub const fn contains(&self) -> bool {
        in_window(self.centre, self.camera, self.width.0)
    }
}

impl DoorParticipationPolicy {
    pub fn admit(requested: Option<&str>) -> Result<Self, DoorParticipationRefusal> {
        match requested {
            None | Some("ProcessOffScreen") => Ok(Self::ProcessOffScreen),
            Some("ViewportOnly") => Ok(Self::ViewportOnly),
            _ => Err(DoorParticipationRefusal::UnsupportedDoorParticipation),
        }
    }

    #[must_use]
    pub const fn selects(self, occupancy: Occupancy, bypass: Bypass, window: Window) -> bool {
        matches!(occupancy, Occupancy::Eligible)
            && (matches!(self, Self::ProcessOffScreen)
                || !matches!(bypass, Bypass::None)
                || window.contains())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorParticipationRefusal {
    DoorParticipationMismatch,
    UnsupportedDoorParticipation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    InvalidDoor,
    UnsupportedContact,
    Actor(PopulationRefusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    SingleBox,
    MultipleBoxes,
    UnknownResponse,
    UnsupportedFamily,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorState {
    pub protection: ProtectionFrames,
    pub radius: Radius,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactPopulation<'a> {
    rules: DoorRules<'a>,
    actors: StationActors,
    policy: DoorParticipationPolicy,
    doors: Vec<(Slot, DoorState)>,
}

#[derive(Clone, Copy)]
pub struct Permissions {
    pub actor_updates: ActorUpdates,
    pub interactions: Interactions,
    pub samus_time: ContactTime,
    pub enemies_time: ContactTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorContactReceipt {
    pub slot: Slot,
    occurrence: usize,
    pub conditions: ContactConditions,
    pub shape: DoorContact,
    pub consumed: Option<projectiles::ShotSlot>,
}

impl DoorContactReceipt {
    #[must_use]
    pub const fn occurrence(&self) -> usize {
        self.occurrence
    }
}

/// The scheduled roster is private and moves with its selection. Only arrivals
/// into free slots can change membership before the next pass.
pub struct PopulationSelection<'a> {
    scheduled: ScheduledActors,
    selected: Vec<Slot>,
    doors: Vec<(Slot, DoorState)>,
    policy: DoorParticipationPolicy,
    rules: DoorRules<'a>,
}

pub struct ContactTurn<'a> {
    pub population: ContactPopulation<'a>,
    pub frame: ActorsFrame,
    pub visits: Vec<DoorContactReceipt>,
}

fn validate(door: &CeresDoor, rules: DoorRules<'_>) -> Result<(), Refusal> {
    if rules.program.can_admit(door.variant, door.cursor) {
        Ok(())
    } else {
        Err(Refusal::InvalidDoor)
    }
}

fn supported(response: Response) -> Result<(), Refusal> {
    if response == Response::SingleBox {
        Ok(())
    } else {
        Err(Refusal::UnsupportedContact)
    }
}

impl<'a> ContactPopulation<'a> {
    pub fn new(
        actors: StationActors,
        policy: Option<DoorParticipationPolicy>,
        rules: DoorRules<'a>,
        mut configure: impl FnMut(Slot, Radius) -> (DoorState, Response),
    ) -> Result<Self, Refusal> {
        let mut doors = Vec::new();
        for Occupied {
            slot,
            occupant: door,
        } in actors.door_slots()
        {
            validate(door, rules)?;
            let (state, response) = configure(slot, rules.rules.door_radii[door.kind()]);
            supported(response)?;
            doors.push((slot, state));
        }
        Ok(Self {
            actors,
            rules,
            policy: policy.unwrap_or_default(),
            doors,
        })
    }
    #[must_use]
    pub const fn actors(&self) -> &StationActors {
        &self.actors
    }
    #[must_use]
    pub const fn policy(&self) -> DoorParticipationPolicy {
        self.policy
    }
    pub fn states(&self) -> impl Iterator<Item = (Slot, DoorState)> + '_ {
        self.doors.iter().copied()
    }
    pub fn restore(
        &mut self,
        saved: &Self,
        requested: Option<&str>,
    ) -> Result<(), DoorParticipationRefusal> {
        let policy = DoorParticipationPolicy::admit(requested)?;
        if policy != saved.policy {
            return Err(DoorParticipationRefusal::DoorParticipationMismatch);
        }
        self.clone_from(saved);
        Ok(())
    }
    fn selected(
        &self,
        Occupied { slot, occupant }: Occupied<'_, StationActor>,
        (camera, bypass): (Pair<Px>, Bypass),
    ) -> Result<Option<Slot>, Refusal> {
        let StationActor::Room(RoomActor::Door(door)) = occupant else {
            return Ok(Some(slot));
        };
        let rules = self.rules;
        validate(door, rules)?;
        let width = match self.states().find(|(at, _)| *at == slot) {
            Some((_, state)) => state.radius.x,
            None => rules.rules.door_radii[door.kind()].x,
        };
        Ok(
            if self.policy.selects(
                Occupancy::Eligible,
                bypass,
                Window {
                    centre: door.position,
                    camera,
                    width,
                },
            ) {
                Some(slot)
            } else {
                None
            },
        )
    }
    /// A held grant supplies no camera and makes no replacement or selection.
    pub fn prepare(
        &self,
        grant: Option<Position>,
        bypass: Bypass,
    ) -> Result<Option<PopulationSelection<'a>>, Refusal> {
        let Some(camera) = grant else { return Ok(None) };
        let rules = self.rules;
        let scheduled = self.actors.schedule();
        let mut selected = Vec::new();
        let origin = Pair {
            x: camera.x.pixel(),
            y: camera.y.pixel(),
        };
        for entry in scheduled.0.occupied() {
            selected.extend(self.selected(entry, (origin, bypass))?);
        }
        Ok(Some(PopulationSelection {
            scheduled,
            selected,
            doors: self.doors.clone(),
            policy: self.policy,
            rules,
        }))
    }
}
pub trait DoorReceiver {
    fn contact(
        &mut self,
        conditions: ContactConditions,
        shape: DoorContact,
    ) -> Option<projectiles::ShotSlot>;
}

impl DoorReceiver for projectiles::State {
    fn contact(
        &mut self,
        conditions: ContactConditions,
        shape: DoorContact,
    ) -> Option<projectiles::ShotSlot> {
        self.contact_door(conditions, shape)
    }
}

impl<'a> PopulationSelection<'a> {
    pub fn occupants(&self) -> impl Iterator<Item = Occupied<'_, StationActor>> {
        self.scheduled
            .0
            .occupied()
            .filter(|entry| self.selected.contains(&entry.slot))
    }
    /// Supply the current weapon candidate. Discard it with the population
    /// if an actor or a later owner refuses the cut.
    pub fn visit(
        self,
        (start, permissions): (&FrameStart, Permissions),
        shots: &mut dyn DoorReceiver,
        mut other: impl FnMut(
            Slot,
            &StationActor,
            u16,
            Option<super::roster::FrameHit>,
        ) -> Result<ActorTurn, PopulationRefusal>,
    ) -> Result<ContactTurn<'a>, Refusal> {
        let Self {
            scheduled,
            selected,
            mut doors,
            policy,
            rules,
        } = self;
        let mut visits = Vec::new();
        let pass = Pass {
            selected,
            doors: &mut doors,
            visits: &mut visits,
            shots,
            permissions,
            rules,
        };
        let turn = scheduled
            .take_turns((start, rules), pass, |at, actor, random, hit| {
                other(at, actor, random, hit)
            })
            .map_err(Refusal::Actor)?;
        Ok(ContactTurn {
            population: ContactPopulation {
                actors: turn.actors,
                rules,
                doors,
                policy,
            },
            frame: turn.frame,
            visits,
        })
    }
}
struct Pass<'a> {
    selected: Vec<Slot>,
    doors: &'a mut [(Slot, DoorState)],
    visits: &'a mut Vec<DoorContactReceipt>,
    shots: &'a mut dyn DoorReceiver,
    permissions: Permissions,
    rules: DoorRules<'a>,
}

impl TurnParticipation for Pass<'_> {
    fn blocking(
        &self,
        entry: Occupied<'_, CeresDoor>,
        doors: &DoorRules<'_>,
    ) -> Option<types::Hitbox> {
        let mut local = doors.rules;
        if let Some((_, state)) = self.doors.iter().find(|(at, _)| *at == entry.slot) {
            local.door_radii[entry.occupant.kind()] = state.radius;
        }
        entry.occupant.blocking(&local, doors.program)
    }

    fn advance(&mut self, slot: Slot, actor: &StationActor) -> bool {
        let permissions = self.permissions;
        if !self.selected.contains(&slot) || permissions.actor_updates == ActorUpdates::Disabled {
            return false;
        }
        let StationActor::Room(RoomActor::Door(door)) = actor else {
            return true;
        };
        let Some((_, state)) = self.doors.iter_mut().find(|(at, _)| *at == slot) else {
            return true;
        };
        let mut local = self.rules.rules;
        local.door_radii[door.kind()] = state.radius;
        let Some(shape) = door.shot_contact(&local, self.rules.program) else {
            return true;
        };
        self.visits
            .push(state.meet((slot, self.visits.len()), shape, (permissions, self.shots)));
        permissions.samus_time == ContactTime::Running
            && permissions.enemies_time == ContactTime::Running
    }
}

impl DoorState {
    #[must_use]
    pub const fn placed(radius: Radius) -> Self {
        Self {
            radius,
            protection: ProtectionFrames(0),
        }
    }

    /// A tangible visit spends protection even when a stopped clock guards
    /// contact. Collision sees the count from before that spend.
    fn meet(
        &mut self,
        (slot, occurrence): (Slot, usize),
        shape: DoorContact,
        (permissions, shots): (Permissions, &mut dyn DoorReceiver),
    ) -> DoorContactReceipt {
        let conditions = ContactConditions {
            actor_updates: permissions.actor_updates,
            interactions: permissions.interactions,
            samus_time: permissions.samus_time,
            enemies_time: permissions.enemies_time,
            processing_membership: ProcessingMembership::Present,
            protection_remaining: self.protection,
        };
        if shape != DoorContact::Passable {
            self.protection.0 = self.protection.0.saturating_sub(1);
        }
        DoorContactReceipt {
            slot,
            occurrence,
            shape,
            conditions,
            consumed: shots.contact(conditions, shape),
        }
    }
}
