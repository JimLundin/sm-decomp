use super::head::PopulationRefusal;
use super::roster::{
    ActorTurn, ActorsFrame, DoorRules, FrameStart, RoomActor, ScheduledActors, StationActor,
    StationActors,
};
use crate::clock::is_in_window;
use crate::door::CeresDoor;
use crate::slots::{Occupied, Slot};
use collision::{
    ActorUpdates, ContactConditions, ContactTime, DoorContact, Interactions, ProcessingMembership,
    ProtectionFrames,
};
use types::{Pair, Parts, Position, Px, Radius};

use super::roster::{Advancement, TurnParticipation};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorRecord {
    pub slot: Slot,
    pub state: DoorState,
}
pub struct Configuration {
    pub state: DoorState,
    pub response: Response,
}
pub struct VisitContext<'a> {
    pub start: &'a FrameStart,
    pub permissions: Permissions,
}
struct Occurrence {
    shape: DoorContact,
    slot: Slot,
    number: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum DoorParticipationPolicy {
    #[default]
    ProcessOffScreen,
    ViewportOnly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum Bypass {
    #[default]
    None,
    Room,
    Frozen,
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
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
    pub const fn is_inside(&self) -> bool {
        is_in_window(self.centre, self.camera, self.width.0)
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
    pub const fn is_selected(self, occupancy: Occupancy, bypass: Bypass, window: Window) -> bool {
        matches!(occupancy, Occupancy::Eligible)
            && (matches!(self, Self::ProcessOffScreen)
                || matches!(bypass, Bypass::Room | Bypass::Frozen | Bypass::Both)
                || window.is_inside())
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
    doors: Vec<DoorRecord>,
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

pub struct PopulationSelection<'a> {
    scheduled: ScheduledActors,
    selected: Vec<Slot>,
    doors: Vec<DoorRecord>,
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

fn configure_door(
    Occupied {
        slot,
        occupant: door,
    }: Occupied<'_, CeresDoor>,
    rules: DoorRules<'_>,
    mut configure: impl FnMut(Slot, Radius) -> Configuration,
) -> Result<DoorRecord, Refusal> {
    validate(door, rules)?;
    let Configuration { state, response } = configure(slot, rules.rules.door_radii[door.kind()]);
    supported(response)?;
    Ok(DoorRecord { slot, state })
}

impl<'a> ContactPopulation<'a> {
    pub fn new(
        actors: StationActors,
        policy: Option<DoorParticipationPolicy>,
        rules: DoorRules<'a>,
        mut configure: impl FnMut(Slot, Radius) -> Configuration,
    ) -> Result<Self, Refusal> {
        let doors = actors
            .door_slots()
            .map(|entry| configure_door(entry, rules, &mut configure))
            .collect::<Result<Vec<_>, Refusal>>()?;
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
    pub fn states(&self) -> impl Iterator<Item = DoorRecord> + '_ {
        self.doors.iter().copied()
    }
    pub fn restore(
        &mut self,
        saved: &Self,
        requested: Option<&str>,
    ) -> Result<(), DoorParticipationRefusal> {
        let policy = DoorParticipationPolicy::admit(requested)?;
        if policy == saved.policy {
            self.clone_from(saved);
            Ok(())
        } else {
            Err(DoorParticipationRefusal::DoorParticipationMismatch)
        }
    }
    fn selected(
        &self,
        Occupied { slot, occupant }: Occupied<'_, StationActor>,
        camera: Pair<Px>,
        bypass: Bypass,
    ) -> Result<Option<Slot>, Refusal> {
        let StationActor::Room(RoomActor::Door(door)) = occupant else {
            return Ok(Some(slot));
        };
        let rules = self.rules;
        validate(door, rules)?;
        let width = match self.states().find(|record| record.slot == slot) {
            Some(DoorRecord { state, .. }) => state.radius.x,
            None => rules.rules.door_radii[door.kind()].x,
        };
        Ok(
            if self.policy.is_selected(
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
    pub fn prepare(
        &self,
        grant: Option<Position>,
        bypass: Bypass,
    ) -> Result<Option<PopulationSelection<'a>>, Refusal> {
        let Some(camera) = grant else { return Ok(None) };
        let rules = self.rules;
        let scheduled = self.actors.schedule();

        let origin = Pair {
            x: camera.x.pixel(),
            y: camera.y.pixel(),
        };
        let selected = scheduled
            .occupied()
            .filter_map(|entry| self.selected(entry, origin, bypass).transpose())
            .collect::<Result<Vec<_>, _>>()?;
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
            .occupied()
            .filter(|entry| self.selected.contains(&entry.slot))
    }
    pub fn visit(
        self,
        VisitContext { start, permissions }: VisitContext<'_>,
        shots: &mut impl DoorReceiver,
        mut other: impl FnMut(
            Slot,
            &StationActor,
            u16,
            Option<super::roster::FrameHit>,
        ) -> Result<ActorTurn, PopulationRefusal>,
    ) -> Result<ContactTurn<'a>, Refusal> {
        let scheduled = self.scheduled;
        let rules = self.rules;
        let mut pass = Pass {
            selected: self.selected,
            doors: self.doors,
            visits: Vec::new(),
            shots,
            permissions,
            rules,
        };
        let turn = scheduled
            .take_turns((start, rules), &mut pass, |at, actor, random, hit| {
                other(at, actor, random, hit)
            })
            .map_err(Refusal::Actor)?;
        Ok(ContactTurn {
            population: ContactPopulation {
                actors: turn.actors,
                rules,
                doors: pass.doors,
                policy: self.policy,
            },
            frame: turn.frame,
            visits: pass.visits,
        })
    }
}
struct Pass<'a, R> {
    selected: Vec<Slot>,
    doors: Vec<DoorRecord>,
    visits: Vec<DoorContactReceipt>,
    shots: &'a mut R,
    permissions: Permissions,
    rules: DoorRules<'a>,
}

impl<R: DoorReceiver> TurnParticipation for Pass<'_, R> {
    fn blocking(
        &self,
        entry: Occupied<'_, CeresDoor>,
        doors: &DoorRules<'_>,
    ) -> Option<types::Hitbox> {
        let hit = entry.occupant.blocking(&doors.rules, doors.program)?;
        let radius = self
            .doors
            .iter()
            .find(|record| record.slot == entry.slot)
            .map(|record| record.state.radius)
            .unwrap_or(hit.radius);
        Some(types::Hitbox {
            centre: hit.centre,
            radius,
        })
    }
    fn decision(&mut self, slot: Slot, actor: &StationActor) -> Advancement {
        let permissions = self.permissions;
        if self.selected.contains(&slot) && permissions.actor_updates == ActorUpdates::Enabled {
            self.contact(slot, actor)
        } else {
            Advancement::Hold
        }
    }
}
impl<R: DoorReceiver> Pass<'_, R> {
    fn contact(&mut self, slot: Slot, actor: &StationActor) -> Advancement {
        let permissions = self.permissions;
        let StationActor::Room(RoomActor::Door(door)) = actor else {
            return Advancement::Run;
        };
        let Some(DoorRecord { state, .. }) =
            self.doors.iter_mut().find(|record| record.slot == slot)
        else {
            return Advancement::Run;
        };
        let Some(current) = door.shot_contact(&self.rules.rules, self.rules.program) else {
            return Advancement::Run;
        };
        let shape = match current {
            DoorContact::Box(hit) => DoorContact::Box(types::Hitbox {
                centre: hit.centre,
                radius: state.radius,
            }),
            DoorContact::Passable | DoorContact::WithoutFigure => current,
        };
        self.visits.push(state.meet(
            Occurrence {
                slot,
                number: self.visits.len(),
                shape,
            },
            permissions,
            self.shots,
        ));
        if permissions.samus_time == ContactTime::Running
            && permissions.enemies_time == ContactTime::Running
        {
            Advancement::Run
        } else {
            Advancement::Hold
        }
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

    fn meet(
        &mut self,
        Occurrence {
            slot,
            number: occurrence,
            shape,
        }: Occurrence,
        permissions: Permissions,
        shots: &mut impl DoorReceiver,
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
            *self = Self {
                protection: ProtectionFrames(self.protection.0.saturating_sub(1)),
                radius: self.radius,
            };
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
