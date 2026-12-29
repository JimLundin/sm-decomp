use core::fmt;

use serde::{Deserialize, Serialize};
use sound::EffectOffer;
use types::{Hit, Hitbox, Pair, Px};

use crate::bosses::ridley::CeresRidley;
use crate::bosses::ridley::colours::RidleyColours;
use crate::bosses::ridley::flyby::{FlybyColourUpdate, QuakeRequest};
use crate::bosses::ridley::getaway::progress::PushAside;
use crate::bosses::ridley::outcome::{CeresDefeat, RidleyOutcome};
use crate::bosses::ridley::waking::RidleyContent;
use crate::colour::ColourRun;
use crate::door::{CeresDoor, DoorProgram, Run};
use crate::population::inputs::Inputs;
use crate::population::rules::Rules;
use crate::population::stage::{DoorColours, ShakeStart, Stage};
use crate::shaft::overlay::{OverlayProgram, OverlayTurn, ShaftOverlay};
use crate::shaft::rotation::ShaftRotation;
use crate::slots::{self, Placement, Slot, Slots, TurnOrder, Turned};
use crate::vent::program::VentPrograms;
use crate::vent::{MountedVent, Vent, VentTurn};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RosterRefused {
    LateHead,
    SecondHead,
    OverCapacity,
    VentWithoutOverlay,
    WarningBeforeReturn,
}

impl fmt::Display for RosterRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::LateHead => "a head actor follows an ordinary actor",
            Self::SecondHead => "the roster has a second head actor",
            Self::OverCapacity => "the roster holds more actors than the station's 32 slots",
            Self::VentWithoutOverlay => "a mounted vent requires an overlay at the head",
            Self::WarningBeforeReturn => {
                "the warning's retained Ridley must have returned the room"
            }
        })
    }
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
    #[serde(rename = "ridley_beaten")]
    pub ridley: RidleyOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerPresence {
    InPassage,
    InTheRoom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameStart {
    pub her: Pair<Px>,
    pub presence: HerPresence,
    pub progress: StationProgress,
    pub shake_frames_left: u16,
    pub random: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShownColours {
    Ridley(RidleyColours, ColourRun),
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
    pub push: Option<PushAside>,
    pub shake: Option<QuakeRequest>,
    pub body_colours: FlybyColourUpdate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningGlowUpdate {
    Keep,
    Publish,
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

#[derive(Clone, Copy, Debug)]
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
    her: Pair<Px>,
    presence: HerPresence,
    shake_frames_left: u16,
}

impl ContactStart {
    const fn read(start: &FrameStart) -> Self {
        Self {
            her: start.her,
            presence: start.presence,
            shake_frames_left: start.shake_frames_left,
        }
    }
}

struct TurnOffer<'a, F> {
    start: ContactStart,
    doors: DoorRules<'a>,
    address: F,
    status: TurnStatus,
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

enum TurnStatus {
    Offering,
    Refused,
}

impl<F: FnMut(Slot, &mut StationActor, u16, Option<FrameHit>) -> Option<ActorTurn>>
    TurnOffer<'_, F>
{
    fn take_turn(&mut self, slots: &mut Slots<StationActor, STATION_SLOTS>, at: Slot) {
        if let Some(mut actor) = slots.take(at) {
            let arrivals = self.visit(at, &mut actor).into_iter().flatten().collect();
            slots.settle(
                at,
                Turned {
                    arrivals,
                    stays: Some(actor),
                },
            );
        }
    }

    fn visit(&mut self, at: Slot, actor: &mut StationActor) -> Option<[StationActor; 2]> {
        match self.status {
            TurnStatus::Refused => None,
            TurnStatus::Offering => match self.answer(at, actor) {
                Some(turn) => self.frame.fold(turn, self.start.presence, &mut self.free),
                None => {
                    self.status = TurnStatus::Refused;
                    None
                }
            },
        }
    }

    fn answer(&mut self, at: Slot, actor: &mut StationActor) -> Option<ActorTurn> {
        let StationActor::Room(RoomActor::Door(door)) = actor else {
            return (self.address)(at, actor, self.frame.random, self.frame.hit);
        };
        let inputs = self.frame.door_inputs(&self.start);
        let run = door.advance(&inputs, &self.doors.rules, self.doors.program)?;
        Some(ActorTurn::new(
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
    #[must_use]
    pub fn colours(&self) -> Vec<ShownColours> {
        self.turns
            .iter()
            .flat_map(|turn| turn.colours.iter().cloned())
            .collect()
    }

    #[must_use]
    pub fn sounds(&self) -> Vec<EffectOffer> {
        self.turns
            .iter()
            .flat_map(|turn| turn.sounds().iter().copied())
            .collect()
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
            her: start.her,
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
        presence: HerPresence,
        free: &mut FreeSlots,
    ) -> Option<[StationActor; 2]> {
        if let Some(start) = turn.shake() {
            self.shake = Some(ShakeUnderWay { start, by: turn.at });
        }
        let hit = turn
            .hit
            .filter(|_| self.hit.is_none() && presence == HerPresence::InTheRoom);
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
pub fn blocking(doors: &[CeresDoor], rules: &Rules, program: &DoorProgram) -> Vec<Hitbox> {
    doors
        .iter()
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

    #[must_use]
    pub fn occupied(&self) -> Vec<(Slot, &StationActor)> {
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
    pub fn ridley_for_turn(&self) -> Option<&CeresRidley> {
        self.ridley()
            .filter(|ridley| !ridley.phase.is_warning_ready())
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
        let ready = self
            .ridley()
            .filter(|ridley| ridley.phase.is_warning_ready())
            .map(|_| WarningState::ready());
        self.warning().or(ready)
    }

    #[must_use]
    pub fn has_lights(&self) -> bool {
        matches!(self.head(), Some(HeadActor::Lights | HeadActor::Overlay(_)))
    }

    #[must_use]
    pub fn is_contact_needed(&self) -> bool {
        self.last_ridley().is_some() || self.overlay().is_some() || !self.vents().is_empty()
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
        self.mounted_vents().is_empty() || (stage == Stage::Escape && rotation.is_some())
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

    #[must_use]
    pub fn room_actors(&self) -> Vec<&RoomActor> {
        self.occupied()
            .into_iter()
            .filter_map(|(_, actor)| match actor {
                StationActor::Room(room) => Some(room),
                StationActor::Head(_) => None,
            })
            .collect()
    }

    #[must_use]
    pub fn doors(&self) -> Vec<&CeresDoor> {
        self.room_actors()
            .into_iter()
            .filter_map(|actor| match actor {
                RoomActor::Door(door) => Some(door),
                RoomActor::Vent(_) | RoomActor::MountedVent(_) => None,
            })
            .collect()
    }

    #[must_use]
    pub fn vents(&self) -> Vec<&Vent> {
        self.room_actors()
            .into_iter()
            .filter_map(|actor| match actor {
                RoomActor::Vent(vent) | RoomActor::MountedVent(MountedVent { vent, .. }) => {
                    Some(vent)
                }
                RoomActor::Door(_) => None,
            })
            .collect()
    }

    #[must_use]
    pub fn mounted_vents(&self) -> Vec<(Slot, &MountedVent)> {
        self.occupied()
            .into_iter()
            .filter_map(|(at, actor)| match actor {
                StationActor::Room(RoomActor::MountedVent(vent)) => Some((at, vent)),
                StationActor::Head(_)
                | StationActor::Room(RoomActor::Door(_) | RoomActor::Vent(_)) => None,
            })
            .collect()
    }

    #[must_use]
    pub fn mounted_vent_mut(&mut self, at: Slot) -> Option<&mut MountedVent> {
        let StationActor::Room(RoomActor::MountedVent(vent)) = self.slots.get_mut(at)? else {
            return None;
        };
        Some(vent)
    }

    fn advance_to_warning(&mut self) {
        if let Some(head) = self.head_mut() {
            warn_after_ridley(head);
        }
    }

    #[must_use]
    pub fn blocking(&self, rules: &Rules, program: &DoorProgram) -> Vec<Hitbox> {
        blocking(
            &Vec::from_iter(self.doors().into_iter().copied()),
            rules,
            program,
        )
    }

    #[must_use]
    pub fn can_restore_doors(&self, program: &DoorProgram) -> bool {
        self.doors()
            .into_iter()
            .all(|door| program.can_admit(door.variant, door.cursor))
    }

    #[must_use]
    pub fn can_restore_vents(&self, programs: &VentPrograms) -> bool {
        self.vents()
            .into_iter()
            .all(|vent| vent.restore(programs).is_some())
    }

    #[must_use]
    pub fn is_overlay_admitted(&self, program: &OverlayProgram) -> bool {
        self.overlay()
            .into_iter()
            .all(|overlay| overlay.is_admitted_by(program))
    }

    #[must_use]
    pub fn has_restorable_ridley(&self, content: &RidleyContent) -> bool {
        self.last_ridley()
            .into_iter()
            .all(|ridley| ridley.restore(content).is_some())
    }

    pub fn take_turns_with(
        &self,
        start: &FrameStart,
        door_rules: DoorRules<'_>,
        mut turn: impl FnMut(Slot, &StationActor, u16) -> Option<ActorTurn>,
    ) -> Option<StationTurn> {
        self.take_turns(start, door_rules, |at, actor, random, _| {
            turn(at, actor, random)
        })
    }

    pub(super) fn take_turns(
        &self,
        start: &FrameStart,
        door_rules: DoorRules<'_>,
        mut turn_actor: impl FnMut(Slot, &mut StationActor, u16, Option<FrameHit>) -> Option<ActorTurn>,
    ) -> Option<StationTurn> {
        let mut candidate = self.clone();
        candidate.advance_to_warning();
        let free = FreeSlots {
            count: candidate.slots.free(),
        };
        let mut offer = TurnOffer {
            frame: ActorsFrame {
                turns: Vec::new(),
                shake: None,
                hit: None,
                blocking: self.blocking(&door_rules.rules, door_rules.program),
                goal: None,
                flyby: None,
                progress: start.progress,
                random: start.random,
            },
            start: ContactStart::read(start),
            doors: door_rules,
            address: &mut turn_actor,
            status: TurnStatus::Offering,
            free,
        };
        for at in candidate.slots.turn_order() {
            offer.take_turn(&mut candidate.slots, at);
        }
        match offer.status {
            TurnStatus::Refused => None,
            TurnStatus::Offering => Some(StationTurn {
                actors: candidate,
                frame: offer.frame,
            }),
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
            rest: actors.room_actors().into_iter().copied().collect(),
        }
    }
}

const fn warn_after_ridley(head: &mut HeadActor) {
    if let Some(warning) = warning_after(head) {
        *head = warning;
    }
}

const fn warning_after(head: &HeadActor) -> Option<HeadActor> {
    match head {
        &HeadActor::Ridley(last) => {
            if last.phase.is_warning_ready() {
                Some(HeadActor::Warning {
                    state: WarningState::ready(),
                    last,
                })
            } else {
                None
            }
        }
        HeadActor::Lights | HeadActor::Overlay(_) | HeadActor::Warning { .. } => None,
    }
}
