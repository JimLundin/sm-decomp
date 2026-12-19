use core::fmt;

use crate::bosses::ridley::getaway::progress::OutOfTheWay;
use crate::bosses::ridley::outcome::{CeresDefeat, RidleyOutcome};
use serde::{Deserialize, Serialize};
use types::bounded_quantity;
use types::{Hit, Hitbox, Pair, Px};

use crate::bosses::ridley::flyby::{FlybyColourUpdate, QuakeRequest};
use crate::bosses::ridley::tail::TAIL_DAMAGE;
use crate::colour::ColourRun;
use crate::door::{CeresDoor, DoorKind, OpeningSound, Run};
use crate::population::inputs::Inputs;
use crate::population::rules::Rules;
use crate::population::stage::{DoorColours, ShakeStart, Stage};
use crate::shaft::overlay::OverlayTurn;
use crate::slots::{self, Placement, Slot, Slots, TurnOrder, Turned};
use crate::vent::VentTurn;

const PUFF_WORTH: u16 = 0;
const STATION_SLOTS: usize = 32;
const LAST_VENT_ORDINAL: u16 = 31;

const STATION_FAMILY: slots::Family = slots::Family {
    placement: Placement::LowestFree,
    turns: TurnOrder::Ascending,
};

type StationSlots = Slots<StationActor, STATION_SLOTS>;

bounded_quantity! {
    pub struct VentOrdinal(Bounded<u8, 0, LAST_VENT_ORDINAL>) as u8;
}

impl VentOrdinal {
    const FIRST: Self = Self(types::bounded::Bounded::LOWEST);

    fn following(self) -> Self {
        self.get()
            .checked_add(1)
            .and_then(Self::new)
            .unwrap_or(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadActor {
    Overlay,
    Ridley,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomActor {
    Door(CeresDoor),
    Vent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationActor {
    Head(HeadActor),
    Room(RoomActor),
}

impl StationActor {
    const fn heads(self) -> bool {
        matches!(self, Self::Head(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RosterRefused {
    LateHead,
    SecondHead,
    OverCapacity,
}

impl fmt::Display for RosterRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::LateHead => "a head actor follows an ordinary actor",
            Self::SecondHead => "the roster has a second head actor",
            Self::OverCapacity => "the roster holds more actors than the station's 32 slots",
        })
    }
}

#[derive(Serialize, Deserialize)]
struct LegacyRoster {
    head: Option<HeadActor>,
    rest: Vec<RoomActor>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "LegacyRoster", into = "LegacyRoster")]
pub struct StationActors {
    slots: StationSlots,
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
pub enum WarningHandoff {
    Waiting,
    Ready,
}

impl From<bool> for WarningHandoff {
    fn from(ready: bool) -> Self {
        if ready { Self::Ready } else { Self::Waiting }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameStart {
    pub her: Pair<Px>,
    pub presence: HerPresence,
    pub progress: StationProgress,
    pub shake_frames_left: u16,
    pub random: u16,
    pub warning: WarningHandoff,
}

impl FrameStart {
    const fn she_can_be_touched(&self) -> bool {
        matches!(self.presence, HerPresence::InTheRoom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum RidleyColours {
    Baby,
    Eye,
    Body,
    GetawayBody,
    GetawayWalls,
    GetawaySpriteWalls,
    FlybyBody,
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
    pub push: Option<OutOfTheWay>,
    pub shake: Option<QuakeRequest>,
    pub body_colours: FlybyColourUpdate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RidleyTurn {
    pub shake: Option<ShakeStart>,
    pub touch: Option<Hit>,
    pub stage: Option<Stage>,
    pub walls: Option<PlacedWalls>,
    pub colours: Vec<(RidleyColours, ColourRun)>,
    pub flyby: Option<FlybyRequests>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningTurn {
    pub defeat: Option<CeresDefeat>,
    pub glow: WarningGlowUpdate,
}

pub trait OwnTurns {
    fn ridley(&mut self) -> RidleyTurn;
    fn warning(&mut self) -> WarningTurn;
    fn overlay(&mut self) -> OverlayTurn;
    fn vent(&mut self, at: Slot, ordinal: VentOrdinal) -> VentTurn;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningGlowUpdate {
    Keep,
    Publish,
}

impl From<bool> for WarningGlowUpdate {
    fn from(publish: bool) -> Self {
        if publish { Self::Publish } else { Self::Keep }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorTurn {
    pub shake_frames_left: u16,
    pub sound: Option<OpeningSound>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnResult {
    pub at: Slot,
    pub shake: Option<ShakeStart>,
    pub drew: Option<u16>,
    pub stage: Option<Stage>,
    pub defeat: Option<CeresDefeat>,
    pub hit: Option<FrameHit>,
    pub placed: Option<PlacedWalls>,
    pub colours: Vec<ShownColours>,
    pub door: Option<DoorTurn>,
    pub vent: Option<VentTurn>,
}

impl TurnResult {
    fn door_run(&self, actors: &StationActors) -> Option<Run> {
        let door = self.door?;
        let StationActor::Room(RoomActor::Door(after)) = actors.get(self.at)? else {
            return None;
        };
        Some(Run {
            door: *after,
            sound: door.sound,
            shake: self.shake,
        })
    }

    const fn quiet(at: Slot) -> Self {
        Self {
            at,
            shake: None,
            drew: None,
            stage: None,
            defeat: None,
            hit: None,
            placed: None,
            colours: Vec::new(),
            door: None,
            vent: None,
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
    pub turns: Vec<TurnResult>,
    pub shake: Option<ShakeUnderWay>,
    pub hit: Option<FrameHit>,
    pub blocking: Vec<Hitbox>,
    pub goal: Option<DoorColours>,
    pub flyby: Option<FlybyRequests>,
    pub progress: StationProgress,
    pub random: u16,
}

impl ActorsFrame {
    pub fn colours(&self) -> impl Iterator<Item = &ShownColours> + '_ {
        self.turns.iter().flat_map(|turn| turn.colours.iter())
    }

    #[must_use]
    pub fn door_runs(&self, actors: &StationActors) -> Vec<Run> {
        self.turns
            .iter()
            .filter_map(|turn| turn.door_run(actors))
            .collect()
    }

    #[must_use]
    pub fn steam_hit(&self, actors: &StationActors) -> Option<Hit> {
        self.hit
            .filter(|hit| {
                matches!(
                    actors.get(hit.by),
                    Some(StationActor::Room(RoomActor::Vent))
                )
            })
            .map(|hit| hit.hit)
    }
}

type Taken = Turned<StationActor, Vec<StationActor>>;

const fn stays(actor: StationActor) -> Taken {
    Turned {
        stays: Some(actor),
        arrivals: Vec::new(),
    }
}

struct TurnsSoFar<'f, D> {
    start: &'f FrameStart,
    rules: &'f Rules,
    next_vent: VentOrdinal,
    free: usize,
    progress: StationProgress,
    random: u16,
    draw: Option<D>,
    shake: Option<ShakeUnderWay>,
    hit: Option<FrameHit>,
    goal: Option<DoorColours>,
    flyby: Option<FlybyRequests>,
    turns: Vec<TurnResult>,
}

enum Reply {
    Door { run: Run, shake_frames_left: u16 },
    Vent(VentTurn),
    Ridley(RidleyTurn),
    Warning(WarningTurn),
    Overlay(OverlayTurn),
}

impl<D: FnOnce(u16) -> u16> TurnsSoFar<'_, D> {
    fn turn(&mut self, at: Slot, actor: StationActor, own: &mut impl OwnTurns) -> Taken {
        let reply = self.reply(at, actor, own);
        self.fold(at, reply)
    }

    fn reply(&mut self, at: Slot, actor: StationActor, own: &mut impl OwnTurns) -> Reply {
        match actor {
            StationActor::Head(HeadActor::Ridley) => Reply::Ridley(own.ridley()),
            StationActor::Head(HeadActor::Warning) => Reply::Warning(own.warning()),
            StationActor::Head(HeadActor::Overlay) => Reply::Overlay(own.overlay()),
            StationActor::Room(RoomActor::Door(door)) => {
                let inputs = Inputs {
                    her: self.start.her,
                    stage: self.progress.stage,
                    random: self.random,
                    shake_frames_left: self.shake_frames_left(),
                    ridley: self.progress.ridley,
                };
                Reply::Door {
                    run: door.run(&inputs, self.rules),
                    shake_frames_left: inputs.shake_frames_left,
                }
            }
            StationActor::Room(RoomActor::Vent) => {
                let ordinal = self.next_vent;
                self.next_vent = ordinal.following();
                Reply::Vent(own.vent(at, ordinal))
            }
        }
    }

    fn fold(&mut self, at: Slot, reply: Reply) -> Taken {
        let (result, taken) = match reply {
            Reply::Door {
                run,
                shake_frames_left,
            } => {
                self.shake_started(at, run.shake);
                let result = TurnResult {
                    shake: run.shake,
                    door: Some(DoorTurn {
                        shake_frames_left,
                        sound: run.sound,
                    }),
                    ..TurnResult::quiet(at)
                };
                (result, stays(StationActor::Room(RoomActor::Door(run.door))))
            }
            Reply::Vent(turn) => {
                let result = TurnResult {
                    hit: self.touched(at, (turn.touch(), PUFF_WORTH)),
                    vent: Some(turn),
                    ..TurnResult::quiet(at)
                };
                (result, stays(StationActor::Room(RoomActor::Vent)))
            }
            Reply::Ridley(turn) => self.fold_ridley(at, turn),
            Reply::Warning(turn) => self.fold_warning(at, turn),
            Reply::Overlay(turn) => {
                let drew = turn
                    .burst
                    .and_then(|_| self.draw.take())
                    .map(|draw| draw(self.random));
                self.random = drew.unwrap_or(self.random);
                let beacon = turn.lights.and_then(|lights| lights.beacon);
                let result = TurnResult {
                    drew,
                    colours: beacon.map(|_| ShownColours::Beacon).into_iter().collect(),
                    ..TurnResult::quiet(at)
                };
                (result, stays(StationActor::Head(HeadActor::Overlay)))
            }
        };
        self.turns.push(result);
        taken
    }

    fn fold_ridley(&mut self, at: Slot, turn: RidleyTurn) -> (TurnResult, Taken) {
        self.shake_started(at, turn.shake);
        let hit = self.touched(at, (turn.touch, TAIL_DAMAGE));
        if let Some(stage) = turn.stage {
            self.progress.stage = stage;
        }
        let arrivals = turn.walls.and_then(|walls| self.admitted(walls));
        let placed = turn.walls.filter(|_| arrivals.is_some());
        if let Some(walls) = placed {
            self.goal = Some(walls.left.colours(self.progress.stage));
        }
        self.flyby = turn.flyby;
        let result = TurnResult {
            shake: turn.shake,
            stage: turn.stage,
            hit,
            placed,
            colours: turn
                .colours
                .into_iter()
                .map(|(set, run)| ShownColours::Ridley(set, run))
                .collect(),
            ..TurnResult::quiet(at)
        };
        let taken = Turned {
            stays: Some(StationActor::Head(HeadActor::Ridley)),
            arrivals: arrivals.into_iter().flatten().collect(),
        };
        (result, taken)
    }

    fn fold_warning(&mut self, at: Slot, turn: WarningTurn) -> (TurnResult, Taken) {
        let stage = turn.defeat.map(|_| Stage::Escape);
        if let Some(stage) = stage {
            self.progress = StationProgress {
                stage,
                ridley: RidleyOutcome::Defeated,
            };
        }
        let colours = match turn.glow {
            WarningGlowUpdate::Keep => Vec::new(),
            WarningGlowUpdate::Publish => vec![ShownColours::Glow],
        };
        let result = TurnResult {
            stage,
            defeat: turn.defeat,
            colours,
            ..TurnResult::quiet(at)
        };
        (result, stays(StationActor::Head(HeadActor::Warning)))
    }

    const fn shake_frames_left(&self) -> u16 {
        let Some(under_way) = self.shake else {
            return self.start.shake_frames_left;
        };
        under_way.start.shake.length
    }

    const fn shake_started(&mut self, at: Slot, shake: Option<ShakeStart>) {
        if let Some(start) = shake {
            self.shake = Some(ShakeUnderWay { start, by: at });
        }
    }

    fn touched(&mut self, at: Slot, (touch, worth): (Option<Hit>, u16)) -> Option<FrameHit> {
        let hits = touch.filter(|_| self.hit.is_none() && self.start.she_can_be_touched());
        let hit = hits.map(|hit| FrameHit { hit, worth, by: at });
        self.hit = hit.or(self.hit);
        hit
    }

    fn admitted(&mut self, walls: PlacedWalls) -> Option<[StationActor; 2]> {
        let pair = walls.arrivals();
        self.free = self.free.checked_sub(pair.len())?;
        Some(pair)
    }
}

#[must_use]
pub fn blocking<'a>(doors: impl IntoIterator<Item = &'a CeresDoor>) -> Vec<Hitbox> {
    doors
        .into_iter()
        .copied()
        .filter(|door| door.kind != DoorKind::GetawayWall && door.phase.solid())
        .map(CeresDoor::hitbox)
        .collect()
}

fn admit(roster: &[StationActor]) -> Result<(), RosterRefused> {
    if roster.len() > STATION_SLOTS {
        return Err(RosterRefused::OverCapacity);
    }
    if !roster.iter().skip(1).any(|actor| actor.heads()) {
        return Ok(());
    }
    match roster.first() {
        Some(StationActor::Head(_)) => Err(RosterRefused::SecondHead),
        Some(StationActor::Room(_)) | None => Err(RosterRefused::LateHead),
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
        StationSlots::slot(ordinal)
    }

    pub fn occupied(&self) -> impl DoubleEndedIterator<Item = (Slot, &StationActor)> {
        self.slots.occupied()
    }

    #[must_use]
    pub fn get(&self, slot: Slot) -> Option<&StationActor> {
        self.slots.get(slot)
    }

    fn roster(&self) -> impl Iterator<Item = StationActor> + '_ {
        self.occupied().map(|(_, actor)| *actor)
    }

    pub fn room_actors(&self) -> impl Iterator<Item = &RoomActor> {
        self.occupied().filter_map(|(_, actor)| match actor {
            StationActor::Room(room) => Some(room),
            StationActor::Head(_) => None,
        })
    }

    pub fn vent_slots(&self) -> impl Iterator<Item = Slot> {
        self.occupied().filter_map(|(slot, actor)| {
            matches!(actor, StationActor::Room(RoomActor::Vent)).then_some(slot)
        })
    }

    pub fn doors(&self) -> impl Iterator<Item = &CeresDoor> {
        self.room_actors().filter_map(|actor| match actor {
            RoomActor::Door(door) => Some(door),
            RoomActor::Vent => None,
        })
    }

    fn warning_takes_his_place(&mut self, start: &FrameStart) {
        if start.warning != WarningHandoff::Ready {
            return;
        }
        if let Some(head) = self.slots.get_mut(Slot::FIRST)
            && *head == StationActor::Head(HeadActor::Ridley)
        {
            *head = StationActor::Head(HeadActor::Warning);
        }
    }

    #[must_use]
    pub fn blocking(&self) -> Vec<Hitbox> {
        blocking(self.doors())
    }

    pub fn take_turns(
        &mut self,
        start: &FrameStart,
        own: &mut impl OwnTurns,
        (next_random, rules): (impl FnOnce(u16) -> u16, &Rules),
    ) -> ActorsFrame {
        let blocking = self.blocking();
        self.warning_takes_his_place(start);
        let mut frame = TurnsSoFar {
            start,
            rules,
            next_vent: VentOrdinal::FIRST,
            free: self.slots.free(),
            progress: start.progress,
            random: start.random,
            draw: Some(next_random),
            shake: None,
            hit: None,
            goal: None,
            flyby: None,
            turns: Vec::new(),
        };
        self.slots
            .take_turns(|at, actor| frame.turn(at, actor, own));
        ActorsFrame {
            turns: frame.turns,
            shake: frame.shake,
            hit: frame.hit,
            blocking,
            goal: frame.goal,
            flyby: frame.flyby,
            progress: frame.progress,
            random: frame.random,
        }
    }

    pub fn leave(&mut self) {
        self.slots.replace([]);
    }

    #[must_use]
    pub fn arrive(
        &mut self,
        placed: Self,
        ridley_stage: Option<Stage>,
        progress: StationProgress,
    ) -> StationProgress {
        let ridley_placed = placed.get(Slot::FIRST) == Some(&StationActor::Head(HeadActor::Ridley));
        *self = placed;
        let Some(stage) = ridley_stage.filter(|_| ridley_placed) else {
            return progress;
        };
        StationProgress { stage, ..progress }
    }
}

impl TryFrom<LegacyRoster> for StationActors {
    type Error = RosterRefused;

    fn try_from(legacy: LegacyRoster) -> Result<Self, Self::Error> {
        let head = legacy.head.map(StationActor::Head);
        let rest = legacy.rest.into_iter().map(StationActor::Room);
        Self::new(head.into_iter().chain(rest).collect())
    }
}

impl From<StationActors> for LegacyRoster {
    fn from(actors: StationActors) -> Self {
        let head = actors.roster().find_map(|actor| match actor {
            StationActor::Head(head) => Some(head),
            StationActor::Room(_) => None,
        });
        let rest = actors
            .roster()
            .filter_map(|actor| match actor {
                StationActor::Room(room) => Some(room),
                StationActor::Head(_) => None,
            })
            .collect();
        Self { head, rest }
    }
}
