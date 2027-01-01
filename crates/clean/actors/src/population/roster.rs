use serde::{Deserialize, Serialize};
use sound::EffectOffer;
use types::{Hit, Hitbox, Pair, Px};

use crate::bosses::ridley::CeresRidley;
use crate::bosses::ridley::colours::RidleyColours;
use crate::bosses::ridley::flyby::{FlybyColourUpdate, QuakeRequest};
use crate::bosses::ridley::getaway::progress::Push;
use crate::bosses::ridley::outcome::{CeresDefeat, RidleyOutcome};
use crate::colour::ColourRun;
use crate::door::{CeresDoor, DoorProgram, Run};
use crate::population::head::PopulationRefusal;
use crate::population::inputs::Inputs;
use crate::population::rules::Rules;
use crate::population::stage::{DoorColours, ShakeStart, Stage};
use crate::shaft::overlay::{OverlayTurn, ShaftOverlay};
use crate::shaft::rotation::ShaftRotation;
use crate::slots::{self, Occupied, Placement, Slot, Slots, TurnOrder, Turned};
use crate::vent::{MountedVent, Vent, VentTurn};
use crate::warning::WarningTurnMode;
use crate::warning::state::WarningState;

const STATION_SLOTS: usize = 32;
const STATION_FAMILY: slots::Family = slots::Family {
    placement: Placement::LowestFree,
    turns: TurnOrder::Ascending,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadActor {
    Lights,
    Overlay(ShaftOverlay),
    Ridley(CeresRidley),
    Warning {
        state: WarningState,
        last: CeresRidley,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomActor {
    Door(CeresDoor),
    Vent(Vent),
    MountedVent(MountedVent),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StationActor {
    Head(Box<HeadActor>),
    Room(RoomActor),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RosterRefused {
    #[error("a head actor follows an ordinary actor")]
    LateHead,
    #[error("the roster has a second head actor")]
    SecondHead,
    #[error("the roster holds more actors than the station's 32 slots")]
    OverCapacity,
    #[error("a mounted vent requires an overlay at the head")]
    VentWithoutOverlay,
    #[error("the warning's retained Ridley must have returned the room")]
    WarningBeforeReturn,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRoster {
    head: Option<HeadActor>,
    rest: Vec<RoomActor>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SavedRoster", into = "SavedRoster")]
pub struct StationActors {
    slots: Slots<StationActor, STATION_SLOTS>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationProgress {
    pub stage: Stage,
    pub ridley: RidleyOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamusPresence {
    InPassage,
    InTheRoom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameStart {
    pub samus: Pair<Px>,
    pub presence: SamusPresence,
    pub progress: StationProgress,
    pub shake_frames_left: u16,
    pub random: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShownColours {
    Ridley(RidleyColours, ColourRun<render::ColourBand>),
    Beacon,
    Glow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedWalls {
    pub left: CeresDoor,
    pub right: CeresDoor,
}

impl PlacedWalls {
    const fn arrivals(self) -> [StationActor; 2] {
        [
            StationActor::Room(RoomActor::Door(self.left)),
            StationActor::Room(RoomActor::Door(self.right)),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlybyRequests {
    pub push: Option<Push>,
    pub shake: Option<QuakeRequest>,
    pub body_colours: FlybyColourUpdate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActorAction {
    Door {
        run: Run,
        shake_frames_left: u16,
    },
    Ridley {
        shake: Option<ShakeStart>,
        stage: Option<Stage>,
        placed: Option<PlacedWalls>,
        flyby: Option<FlybyRequests>,
        sounds: Vec<EffectOffer>,
        picture_sound: Option<EffectOffer>,
        late_room_sound: Option<EffectOffer>,
    },
    Warning {
        defeat: Option<CeresDefeat>,
        sound: Option<EffectOffer>,
    },
    Overlay {
        turn: OverlayTurn,
        drew: Option<u16>,
    },
    Vent(VentTurn),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorTurn {
    pub at: Slot,
    pub action: ActorAction,
    pub hit: Option<FrameHit>,
    pub colours: Vec<ShownColours>,
}

const fn overlay_sounds(turn: &OverlayTurn) -> &[EffectOffer] {
    let Some(burst) = &turn.burst else {
        return &[];
    };
    core::slice::from_ref(&burst.sound)
}

impl ActorTurn {
    #[must_use]
    pub const fn new(at: Slot, action: ActorAction) -> Self {
        Self {
            at,
            action,
            hit: None,
            colours: Vec::new(),
        }
    }

    #[must_use]
    pub const fn shake(&self) -> Option<ShakeStart> {
        match self.action {
            ActorAction::Door {
                run: Run { shake, .. },
                ..
            }
            | ActorAction::Ridley { shake, .. } => shake,
            ActorAction::Warning { .. } | ActorAction::Overlay { .. } | ActorAction::Vent(_) => {
                None
            }
        }
    }

    #[must_use]
    pub const fn drew(&self) -> Option<u16> {
        match self.action {
            ActorAction::Overlay { drew, .. } => drew,
            ActorAction::Door { .. }
            | ActorAction::Ridley { .. }
            | ActorAction::Warning { .. }
            | ActorAction::Vent(_) => None,
        }
    }

    #[must_use]
    pub const fn stage(&self) -> Option<Stage> {
        match self.action {
            ActorAction::Ridley { stage, .. } => stage,
            ActorAction::Warning {
                defeat: Some(_), ..
            } => Some(Stage::Escape),
            ActorAction::Door { .. }
            | ActorAction::Warning { defeat: None, .. }
            | ActorAction::Overlay { .. }
            | ActorAction::Vent(_) => None,
        }
    }

    #[must_use]
    pub const fn placed(&self) -> Option<PlacedWalls> {
        match self.action {
            ActorAction::Ridley { placed, .. } => placed,
            ActorAction::Door { .. }
            | ActorAction::Warning { .. }
            | ActorAction::Overlay { .. }
            | ActorAction::Vent(_) => None,
        }
    }

    #[must_use]
    pub const fn vent(&self) -> Option<VentTurn> {
        match self.action {
            ActorAction::Vent(turn) => Some(turn),
            ActorAction::Door { .. }
            | ActorAction::Ridley { .. }
            | ActorAction::Warning { .. }
            | ActorAction::Overlay { .. } => None,
        }
    }

    #[must_use]
    pub fn sounds(&self) -> &[EffectOffer] {
        match &self.action {
            ActorAction::Door { run, .. } => &run.sounds,
            ActorAction::Ridley { sounds, .. } => sounds,
            ActorAction::Warning { sound, .. } => sound.as_slice(),
            ActorAction::Overlay { turn, .. } => overlay_sounds(turn),
            ActorAction::Vent(_) => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeUnderWay {
    pub start: ShakeStart,
    pub by: Slot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHit {
    pub hit: Hit,
    pub worth: u16,
    pub by: Slot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorsFrame {
    pub turns: Vec<ActorTurn>,
    pub shake: Option<ShakeUnderWay>,
    pub hit: Option<FrameHit>,
    pub blocking: Vec<Hitbox>,
    pub goal: Option<DoorColours>,
    pub flyby: Option<FlybyRequests>,
    pub progress: StationProgress,
    pub random: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorRules<'a> {
    pub rules: Rules,
    pub program: &'a DoorProgram,
}

#[derive(Debug)]
pub struct StationTurn {
    pub actors: StationActors,
    pub frame: ActorsFrame,
}

struct ContactStart {
    samus: Pair<Px>,
    presence: SamusPresence,
    shake_frames_left: u16,
}

impl ContactStart {
    const fn read(start: &FrameStart) -> Self {
        Self {
            samus: start.samus,
            presence: start.presence,
            shake_frames_left: start.shake_frames_left,
        }
    }
}

struct TurnOffer<'a, F> {
    start: ContactStart,
    doors: DoorRules<'a>,
    address: &'a mut F,
    status: Result<(), PopulationRefusal>,
    frame: ActorsFrame,
    free: FreeSlots,
}

struct FreeSlots {
    count: usize,
}

impl FreeSlots {
    fn admit(&mut self, arrivals: [StationActor; 2]) -> Option<[StationActor; 2]> {
        self.count = self.count.checked_sub(arrivals.len())?;
        Some(arrivals)
    }
}

impl<
    F: FnMut(Slot, &mut StationActor, u16, Option<FrameHit>) -> Result<ActorTurn, PopulationRefusal>,
> TurnOffer<'_, F>
{
    fn visit(&mut self, at: Slot, actor: &mut StationActor) -> Option<[StationActor; 2]> {
        self.status.ok()?;
        match self.answer(at, actor) {
            Ok(turn) => self.frame.fold(turn, self.start.presence, &mut self.free),
            Err(reason) => {
                self.status = Err(reason);
                None
            }
        }
    }

    fn answer(
        &mut self,
        at: Slot,
        actor: &mut StationActor,
    ) -> Result<ActorTurn, PopulationRefusal> {
        let StationActor::Room(RoomActor::Door(door)) = actor else {
            return (self.address)(at, actor, self.frame.random, self.frame.hit);
        };
        let inputs = self.frame.door_inputs(&self.start);
        let run = door
            .advance(&inputs, &self.doors.rules, self.doors.program)
            .ok_or(PopulationRefusal::Station)?;
        Ok(ActorTurn::new(
            at,
            ActorAction::Door {
                run,
                shake_frames_left: inputs.shake_frames_left,
            },
        ))
    }
}

impl StationProgress {
    pub(crate) const fn reach(&mut self, stage: Stage) {
        self.stage = stage;
    }

    const fn after_turn(self, turn: &ActorTurn) -> Self {
        let ridley = if matches!(
            turn.action,
            ActorAction::Warning {
                defeat: Some(_),
                ..
            }
        ) {
            RidleyOutcome::Defeated
        } else {
            self.ridley
        };
        let stage = match turn.stage() {
            Some(reached) => reached,
            None => self.stage,
        };
        Self { stage, ridley }
    }
}

impl ActorsFrame {
    pub fn colours(&self) -> impl Iterator<Item = &ShownColours> {
        self.turns.iter().flat_map(|turn| &turn.colours)
    }

    pub fn sounds(&self) -> impl Iterator<Item = EffectOffer> {
        self.turns
            .iter()
            .flat_map(|turn| turn.sounds().iter().copied())
    }

    #[must_use]
    pub fn door_runs(&self) -> Vec<Run> {
        self.turns
            .iter()
            .filter_map(|turn| match &turn.action {
                ActorAction::Door { run, .. } => Some(run.clone()),
                ActorAction::Ridley { .. }
                | ActorAction::Warning { .. }
                | ActorAction::Overlay { .. }
                | ActorAction::Vent(_) => None,
            })
            .collect()
    }

    #[must_use]
    pub fn overlay(&self) -> Option<OverlayTurn> {
        self.turns.iter().find_map(|turn| match turn.action {
            ActorAction::Overlay {
                turn: overlay_turn, ..
            } => Some(overlay_turn),
            ActorAction::Door { .. }
            | ActorAction::Ridley { .. }
            | ActorAction::Warning { .. }
            | ActorAction::Vent(_) => None,
        })
    }

    #[must_use]
    pub fn steam_hit(&self, actors: &StationActors) -> Option<Hit> {
        let hit = self.hit?;
        match actors.get(hit.by) {
            Some(StationActor::Room(RoomActor::Vent(_) | RoomActor::MountedVent(_))) => {
                Some(hit.hit)
            }
            _ => None,
        }
    }

    const fn door_inputs(&self, start: &ContactStart) -> Inputs {
        Inputs {
            samus: start.samus,
            stage: self.progress.stage,
            random: self.random,
            shake_frames_left: match self.shake {
                Some(shake) => shake.start.shake.length,
                None => start.shake_frames_left,
            },
            ridley: self.progress.ridley,
        }
    }

    fn place_walls(
        &mut self,
        placed: &mut Option<PlacedWalls>,
        free: &mut FreeSlots,
    ) -> Option<[StationActor; 2]> {
        let walls = placed.take()?;
        let arrivals = free.admit(walls.arrivals())?;
        self.goal = Some(placed.insert(walls).left.colours(self.progress.stage));
        Some(arrivals)
    }

    fn fold(
        &mut self,
        mut turn: ActorTurn,
        presence: SamusPresence,
        free: &mut FreeSlots,
    ) -> Option<[StationActor; 2]> {
        if let Some(start) = turn.shake() {
            self.shake = Some(ShakeUnderWay { start, by: turn.at });
        }
        let hit = turn
            .hit
            .filter(|_| self.hit.is_none() && presence == SamusPresence::InTheRoom);
        self.hit = self.hit.or(hit);
        self.progress = self.progress.after_turn(&turn);
        if let Some(random) = turn.drew() {
            self.random = random;
        }
        let arrivals = match &mut turn.action {
            ActorAction::Ridley { flyby, placed, .. } => {
                let requests = flyby.as_ref().copied();
                self.flyby = self.flyby.or(requests);
                self.place_walls(placed, free)
            }
            ActorAction::Door { .. }
            | ActorAction::Warning { .. }
            | ActorAction::Overlay { .. }
            | ActorAction::Vent(_) => None,
        };
        self.turns.push(ActorTurn { hit, ..turn });
        arrivals
    }
}

#[must_use]
pub fn blocking<'door>(
    doors: impl IntoIterator<Item = &'door CeresDoor>,
    rules: &Rules,
    program: &DoorProgram,
) -> Vec<Hitbox> {
    doors
        .into_iter()
        .filter_map(|door| door.blocking(rules, program))
        .collect()
}

fn admit(roster: &[StationActor]) -> Result<(), RosterRefused> {
    if roster.len() > STATION_SLOTS {
        Err(RosterRefused::OverCapacity)
    } else {
        let Some((first, rest)) = roster.split_first() else {
            return Ok(());
        };
        let head = match first {
            StationActor::Head(head) => Some(head.as_ref()),
            StationActor::Room(_) => None,
        };
        refuse_late_head(head, rest)?;
        refuse_early_warning(head)?;
        refuse_lone_vent(head, roster)
    }
}

fn refuse_late_head(head: Option<&HeadActor>, rest: &[StationActor]) -> Result<(), RosterRefused> {
    match rest
        .iter()
        .find(|actor| matches!(actor, StationActor::Head(_)))
    {
        Some(_) => Err(match head {
            Some(_) => RosterRefused::SecondHead,
            None => RosterRefused::LateHead,
        }),
        None => Ok(()),
    }
}

const fn refuse_early_warning(head: Option<&HeadActor>) -> Result<(), RosterRefused> {
    match head {
        Some(HeadActor::Warning { last, .. }) => {
            if last.phase.is_warning_ready() {
                Ok(())
            } else {
                Err(RosterRefused::WarningBeforeReturn)
            }
        }
        Some(HeadActor::Lights | HeadActor::Overlay(_) | HeadActor::Ridley(_)) | None => Ok(()),
    }
}

fn refuse_lone_vent(
    head: Option<&HeadActor>,
    roster: &[StationActor],
) -> Result<(), RosterRefused> {
    match head {
        Some(HeadActor::Overlay(_)) => Ok(()),
        Some(HeadActor::Lights | HeadActor::Ridley(_) | HeadActor::Warning { .. }) | None => {
            match roster
                .iter()
                .find(|actor| matches!(actor, StationActor::Room(RoomActor::MountedVent(_))))
            {
                Some(_) => Err(RosterRefused::VentWithoutOverlay),
                None => Ok(()),
            }
        }
    }
}

impl StationActors {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            slots: Slots::new(STATION_FAMILY),
        }
    }

    pub fn new(roster: Vec<StationActor>) -> Result<Self, RosterRefused> {
        let mut actors = Self::empty();
        actors.replace(roster)?;
        Ok(actors)
    }

    pub fn replace(&mut self, roster: Vec<StationActor>) -> Result<(), RosterRefused> {
        admit(&roster)?;
        self.slots.replace(roster);
        Ok(())
    }

    #[must_use]
    pub fn slot(ordinal: u8) -> Option<Slot> {
        Slots::<StationActor, STATION_SLOTS>::slot(ordinal)
    }

    pub fn occupied(&self) -> impl DoubleEndedIterator<Item = Occupied<'_, StationActor>> {
        self.slots.occupied()
    }

    #[must_use]
    pub fn get(&self, slot: Slot) -> Option<&StationActor> {
        self.slots.get(slot)
    }

    #[must_use]
    pub fn head(&self) -> Option<&HeadActor> {
        match self.get(Slot::FIRST)? {
            StationActor::Head(head) => Some(head),
            StationActor::Room(_) => None,
        }
    }

    fn head_mut(&mut self) -> Option<&mut HeadActor> {
        match self.slots.get_mut(Slot::FIRST)? {
            StationActor::Head(head) => Some(head),
            StationActor::Room(_) => None,
        }
    }

    #[must_use]
    pub fn ridley(&self) -> Option<&CeresRidley> {
        let HeadActor::Ridley(ridley) = self.head()? else {
            return None;
        };
        Some(ridley)
    }

    #[must_use]
    pub fn ridley_mut(&mut self) -> Option<&mut CeresRidley> {
        let HeadActor::Ridley(ridley) = self.head_mut()? else {
            return None;
        };
        Some(ridley)
    }

    #[must_use]
    pub fn last_ridley(&self) -> Option<&CeresRidley> {
        match self.head()? {
            HeadActor::Ridley(ridley) | HeadActor::Warning { last: ridley, .. } => Some(ridley),
            HeadActor::Lights | HeadActor::Overlay(_) => None,
        }
    }

    #[must_use]
    pub fn warning(&self) -> Option<WarningState> {
        let &HeadActor::Warning { state, .. } = self.head()? else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn warning_for_turn(&self) -> Option<WarningState> {
        self.warning()
            .or_else(|| self.ridley().and_then(warning_after))
    }

    #[must_use]
    pub fn has_lights(&self) -> bool {
        matches!(self.head(), Some(HeadActor::Lights | HeadActor::Overlay(_)))
    }

    #[must_use]
    pub fn is_contact_needed(&self) -> bool {
        self.last_ridley().is_some() || self.overlay().is_some() || self.vents().next().is_some()
    }

    #[must_use]
    pub fn can_accept_shaft(&self, stage: Stage, rotation: Option<&ShaftRotation>) -> bool {
        self.can_mount_vents(stage, rotation) && self.can_hold_rotation(stage, rotation)
    }

    fn can_hold_rotation(&self, stage: Stage, rotation: Option<&ShaftRotation>) -> bool {
        (rotation.is_some() && self.overlay().is_some())
            || (rotation.is_none() && self.can_light_unrotated(stage))
    }

    fn can_mount_vents(&self, stage: Stage, rotation: Option<&ShaftRotation>) -> bool {
        self.mounted_vents().next().is_none() || (stage == Stage::Escape && rotation.is_some())
    }

    fn can_light_unrotated(&self, stage: Stage) -> bool {
        stage != Stage::Escape || !self.has_lights()
    }

    #[must_use]
    pub fn overlay(&self) -> Option<&ShaftOverlay> {
        let HeadActor::Overlay(overlay) = self.head()? else {
            return None;
        };
        Some(overlay)
    }

    #[must_use]
    pub fn overlay_mut(&mut self) -> Option<&mut ShaftOverlay> {
        let HeadActor::Overlay(overlay) = self.head_mut()? else {
            return None;
        };
        Some(overlay)
    }

    pub fn room_actors(&self) -> impl DoubleEndedIterator<Item = &RoomActor> {
        self.occupied()
            .filter_map(|occupied| match occupied.occupant {
                StationActor::Room(room) => Some(room),
                StationActor::Head(_) => None,
            })
    }

    pub fn doors(&self) -> impl DoubleEndedIterator<Item = &CeresDoor> {
        self.door_slots().map(|entry| entry.occupant)
    }

    pub(super) fn door_slots(&self) -> impl DoubleEndedIterator<Item = Occupied<'_, CeresDoor>> {
        self.occupied()
            .filter_map(|Occupied { slot, occupant }| match occupant {
                StationActor::Room(RoomActor::Door(door)) => Some(Occupied {
                    slot,
                    occupant: door,
                }),
                StationActor::Head(_)
                | StationActor::Room(RoomActor::Vent(_) | RoomActor::MountedVent(_)) => None,
            })
    }

    pub fn vents(&self) -> impl DoubleEndedIterator<Item = &Vent> {
        self.vent_slots().map(|entry| entry.occupant)
    }

    pub(super) fn vent_slots(&self) -> impl DoubleEndedIterator<Item = Occupied<'_, Vent>> {
        self.occupied()
            .filter_map(|Occupied { slot, occupant }| match occupant {
                StationActor::Room(
                    RoomActor::Vent(vent) | RoomActor::MountedVent(MountedVent { vent, .. }),
                ) => Some(Occupied {
                    slot,
                    occupant: vent,
                }),
                StationActor::Head(_) | StationActor::Room(RoomActor::Door(_)) => None,
            })
    }

    pub fn mounted_vents(&self) -> impl DoubleEndedIterator<Item = Occupied<'_, MountedVent>> {
        self.occupied()
            .filter_map(|Occupied { slot, occupant }| match occupant {
                StationActor::Room(RoomActor::MountedVent(vent)) => Some(Occupied {
                    slot,
                    occupant: vent,
                }),
                StationActor::Head(_)
                | StationActor::Room(RoomActor::Door(_) | RoomActor::Vent(_)) => None,
            })
    }

    #[must_use]
    pub fn mounted_vent_mut(&mut self, at: Slot) -> Option<&mut MountedVent> {
        let StationActor::Room(RoomActor::MountedVent(vent)) = self.slots.get_mut(at)? else {
            return None;
        };
        Some(vent)
    }

    #[must_use]
    pub fn schedule(&self) -> ScheduledActors {
        let mut candidate = self.clone();
        if let Some(head) = candidate.head_mut() {
            head.warn_after_ridley();
        }
        ScheduledActors(candidate)
    }

    pub(super) fn schedule_wait(&self) -> ScheduledActors {
        ScheduledActors(self.clone())
    }

    #[must_use]
    pub fn blocking(&self, rules: &Rules, program: &DoorProgram) -> Vec<Hitbox> {
        blocking(self.doors(), rules, program)
    }

    pub fn take_turns_with(
        &self,
        start: &FrameStart,
        door_rules: DoorRules<'_>,
        mut turn: impl FnMut(Slot, &StationActor, u16) -> Option<ActorTurn>,
    ) -> Option<StationTurn> {
        self.schedule()
            .take_turns(
                (start, door_rules),
                &mut AllActors,
                |at, actor, random, _| turn(at, actor, random).ok_or(PopulationRefusal::Station),
            )
            .ok()
    }
}

pub struct ScheduledActors(StationActors);

pub(super) enum Advancement {
    Run,
    Hold,
}
pub(super) trait TurnParticipation {
    fn blocking(&self, entry: Occupied<'_, CeresDoor>, doors: &DoorRules<'_>) -> Option<Hitbox> {
        entry.occupant.blocking(&doors.rules, doors.program)
    }
    fn decision(&mut self, slot: Slot, actor: &StationActor) -> Advancement;
}

struct AllActors;
impl TurnParticipation for AllActors {
    fn decision(&mut self, _: Slot, _: &StationActor) -> Advancement {
        Advancement::Run
    }
}

pub(super) enum ActorVisit<'a> {
    Head {
        actor: &'a mut HeadActor,
        random: u16,
    },
    Room {
        actor: &'a mut RoomActor,
        hit: Option<FrameHit>,
    },
}

impl StationActor {
    fn visit(&mut self, random: u16, hit: Option<FrameHit>) -> ActorVisit<'_> {
        match self {
            Self::Head(actor) => ActorVisit::Head { actor, random },
            Self::Room(actor) => ActorVisit::Room { actor, hit },
        }
    }
}

impl ScheduledActors {
    pub(super) fn occupied(&self) -> impl Iterator<Item = Occupied<'_, StationActor>> {
        self.0.occupied()
    }
    #[must_use]
    pub fn warning_mode(&self, mode: WarningTurnMode) -> Option<WarningTurnMode> {
        self.0.warning().map(|_| mode)
    }

    pub(super) fn run(
        self,
        start: &FrameStart,
        doors: DoorRules<'_>,
        mut visit: impl FnMut(Slot, ActorVisit<'_>) -> Result<ActorTurn, PopulationRefusal>,
    ) -> Result<StationTurn, PopulationRefusal> {
        self.take_turns((start, doors), &mut AllActors, |at, actor, random, hit| {
            visit(at, actor.visit(random, hit))
        })
    }

    pub(super) fn take_turns(
        self,
        (start, door_rules): (&FrameStart, DoorRules<'_>),
        participation: &mut impl TurnParticipation,
        mut turn_actor: impl FnMut(
            Slot,
            &mut StationActor,
            u16,
            Option<FrameHit>,
        ) -> Result<ActorTurn, PopulationRefusal>,
    ) -> Result<StationTurn, PopulationRefusal> {
        let Self(mut candidate) = self;
        let free = FreeSlots {
            count: candidate.slots.free(),
        };
        let mut offer = TurnOffer {
            frame: candidate.start_frame(start, &door_rules, participation),
            start: ContactStart::read(start),
            doors: door_rules,
            address: &mut turn_actor,
            status: Ok(()),
            free,
        };
        candidate.slots.take_turns(|at, mut actor| Turned {
            arrivals: if offer.status.is_ok()
                && matches!(participation.decision(at, &actor), Advancement::Run)
            {
                offer.visit(at, &mut actor).into_iter().flatten().collect()
            } else {
                Vec::new()
            },
            stays: Some(actor),
        });
        offer.status?;
        Ok(StationTurn {
            actors: candidate,
            frame: offer.frame,
        })
    }
}

impl StationActors {
    fn start_frame(
        &self,
        start: &FrameStart,
        doors: &DoorRules<'_>,
        participation: &impl TurnParticipation,
    ) -> ActorsFrame {
        ActorsFrame {
            turns: Vec::new(),
            shake: None,
            hit: None,
            blocking: self
                .door_slots()
                .filter_map(|entry| participation.blocking(entry, doors))
                .collect(),
            goal: None,
            flyby: None,
            progress: start.progress,
            random: start.random,
        }
    }

    pub fn leave(&mut self) {
        self.slots.replace(Vec::new());
    }

    #[must_use]
    pub fn arrive(
        &mut self,
        placed: Self,
        ridley_stage: Option<Stage>,
        progress: StationProgress,
    ) -> StationProgress {
        let stage = match ridley_stage.filter(|_| placed.ridley().is_some()) {
            Some(stage) => stage,
            None => progress.stage,
        };
        let Self { slots } = placed;
        self.slots = slots;
        StationProgress { stage, ..progress }
    }
}

impl TryFrom<SavedRoster> for StationActors {
    type Error = RosterRefused;

    fn try_from(saved: SavedRoster) -> Result<Self, Self::Error> {
        let head = saved.head.map(|head| StationActor::Head(Box::new(head)));
        let rest = saved.rest.into_iter().map(StationActor::Room);
        Self::new(head.into_iter().chain(rest).collect())
    }
}

impl From<StationActors> for SavedRoster {
    fn from(actors: StationActors) -> Self {
        Self {
            head: actors.head().copied(),
            rest: actors.room_actors().copied().collect(),
        }
    }
}

impl HeadActor {
    const fn warn_after_ridley(&mut self) {
        if let Self::Ridley(last) = *self {
            *self = match warning_after(&last) {
                Some(state) => Self::Warning { state, last },
                None => Self::Ridley(last),
            };
        }
    }
}

const fn warning_after(last: &CeresRidley) -> Option<WarningState> {
    if last.phase.is_warning_ready() {
        Some(WarningState::ready())
    } else {
        None
    }
}
