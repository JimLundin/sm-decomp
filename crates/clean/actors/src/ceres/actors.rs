use crate::ceres::ceres_getaway::OutOfTheWay;
use crate::clearing::Clearing;
use serde::{Deserialize, Serialize};
use types::{Hit, Pair, Px};

use crate::ceres::door::{CeresDoor, DoorKind, OpeningSound};
use crate::ceres::flyby::QuakeRequest;
use crate::ceres::inputs::Inputs;
use crate::ceres::rules::Rules;
use crate::ceres::shaft_overlay::OverlayTurn;
use crate::ceres::station::{DoorColours, ShakeStart, Stage};
use crate::ceres::steam::VentTurn;
use crate::ceres::tail::TAIL_DAMAGE;

const PUFF_WORTH: u16 = 0;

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationActors {
    pub head: Option<HeadActor>,
    pub rest: Vec<RoomActor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActorPosition(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationProgress {
    pub stage: Stage,
    pub ridley_beaten: bool,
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
    pub warning_ready: bool,
}

impl FrameStart {
    const fn she_can_be_touched(&self) -> bool {
        matches!(self.presence, HerPresence::InTheRoom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RidleyColours {
    Baby,
    Eye,
    Body,
    GetawayBody,
    GetawayWalls,
    GetawaySpriteWalls,
    FlybyBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownColours {
    Ridley(RidleyColours),
    Beacon,
    Glow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedWalls {
    pub left: CeresDoor,
    pub right: CeresDoor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlybyRequests {
    pub push: Option<OutOfTheWay>,
    pub shake: Option<QuakeRequest>,
    pub body_colours: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RidleyTurn {
    pub shake: Option<ShakeStart>,
    pub touch: Option<Hit>,
    pub stage: Option<Stage>,
    pub walls: Option<PlacedWalls>,
    pub colours: Vec<RidleyColours>,
    pub flyby: Option<FlybyRequests>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningTurn {
    pub starts_escape: bool,
    pub glow: bool,
}

pub trait OwnTurns {
    fn ridley(&mut self) -> RidleyTurn;
    fn warning(&mut self) -> WarningTurn;
    fn overlay(&mut self) -> OverlayTurn;
    fn vent(&mut self, at: ActorPosition) -> VentTurn;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorTurn {
    pub shake_frames_left: u16,
    pub sound: Option<OpeningSound>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnResult {
    pub at: ActorPosition,
    pub shake: Option<ShakeStart>,
    pub drew: Option<u16>,
    pub stage: Option<Stage>,
    pub beats_ridley: bool,
    pub hit: bool,
    pub placed: Option<PlacedWalls>,
    pub colours: Vec<ShownColours>,
    pub door: Option<DoorTurn>,
    pub vent: Option<VentTurn>,
}

impl TurnResult {
    const fn quiet(at: ActorPosition) -> Self {
        Self {
            at,
            shake: None,
            drew: None,
            stage: None,
            beats_ridley: false,
            hit: false,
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
    pub by: ActorPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHit {
    pub hit: Hit,
    pub worth: u16,
    pub by: ActorPosition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorsFrame {
    pub turns: Vec<TurnResult>,
    pub shake: Option<ShakeUnderWay>,
    pub hit: Option<FrameHit>,
    pub blocking: Vec<ActorPosition>,
    pub goal: Option<DoorColours>,
    pub flyby: Option<FlybyRequests>,
    pub progress: StationProgress,
    pub random: u16,
}

impl ActorsFrame {
    pub fn colours(&self) -> impl Iterator<Item = ShownColours> + '_ {
        self.turns
            .iter()
            .flat_map(|turn| turn.colours.iter().copied())
    }
}

struct TurnsSoFar<D> {
    progress: StationProgress,
    random: u16,
    draw: Option<D>,
    shake: Option<ShakeUnderWay>,
    hit: Option<FrameHit>,
    goal: Option<DoorColours>,
    flyby: Option<FlybyRequests>,
    turns: Vec<TurnResult>,
}

impl<D: FnOnce(u16) -> u16> TurnsSoFar<D> {
    fn shake_frames_left(&self, start: &FrameStart) -> u16 {
        self.shake.map_or(start.shake_frames_left, |under_way| {
            under_way.start.shake.length
        })
    }

    const fn shake_started(&mut self, at: ActorPosition, shake: Option<ShakeStart>) {
        if let Some(start) = shake {
            self.shake = Some(ShakeUnderWay { start, by: at });
        }
    }

    fn touched(
        &mut self,
        at: ActorPosition,
        touch: Option<Hit>,
        worth: u16,
        start: &FrameStart,
    ) -> bool {
        let hits = touch.filter(|_| self.hit.is_none() && start.she_can_be_touched());
        self.hit = hits.map(|hit| FrameHit { hit, worth, by: at }).or(self.hit);
        hits.is_some()
    }

    fn door(
        &mut self,
        at: ActorPosition,
        door: CeresDoor,
        start: &FrameStart,
        rules: &Rules,
    ) -> CeresDoor {
        let inputs = Inputs {
            her: start.her,
            stage: self.progress.stage,
            random: self.random,
            shake_frames_left: self.shake_frames_left(start),
            ridley_beaten: self.progress.ridley_beaten,
        };
        let run = door.run(&inputs, rules);
        self.shake_started(at, run.shake);
        self.turns.push(TurnResult {
            shake: run.shake,
            door: Some(DoorTurn {
                shake_frames_left: inputs.shake_frames_left,
                sound: run.sound,
            }),
            ..TurnResult::quiet(at)
        });
        run.door
    }

    fn vent(&mut self, at: ActorPosition, turn: VentTurn, start: &FrameStart) {
        let hit = self.touched(at, turn.touch(), PUFF_WORTH, start);
        self.turns.push(TurnResult {
            hit,
            vent: Some(turn),
            ..TurnResult::quiet(at)
        });
    }

    fn ridley(&mut self, turn: RidleyTurn, rest: &mut Vec<RoomActor>, start: &FrameStart) {
        let at = ActorPosition(0);
        self.shake_started(at, turn.shake);
        let hit = self.touched(at, turn.touch, TAIL_DAMAGE, start);
        if let Some(stage) = turn.stage {
            self.progress.stage = stage;
        }
        if let Some(walls) = turn.walls {
            rest.extend([RoomActor::Door(walls.left), RoomActor::Door(walls.right)]);
            self.goal = Some(walls.left.colours(self.progress.stage));
        }
        self.flyby = turn.flyby;
        self.turns.push(TurnResult {
            shake: turn.shake,
            stage: turn.stage,
            hit,
            placed: turn.walls,
            colours: turn.colours.into_iter().map(ShownColours::Ridley).collect(),
            ..TurnResult::quiet(at)
        });
    }

    fn warning(&mut self, turn: WarningTurn) {
        let at = ActorPosition(0);
        let stage = turn.starts_escape.then_some(Stage::Escape);
        if turn.starts_escape {
            self.progress = StationProgress {
                stage: Stage::Escape,
                ridley_beaten: true,
            };
        }
        self.turns.push(TurnResult {
            stage,
            beats_ridley: turn.starts_escape,
            colours: turn
                .glow
                .then_some(ShownColours::Glow)
                .into_iter()
                .collect(),
            ..TurnResult::quiet(at)
        });
    }

    fn overlay(&mut self, turn: &OverlayTurn) {
        let at = ActorPosition(0);
        let drew = turn
            .burst
            .and_then(|_| self.draw.take())
            .map(|draw| draw(self.random));
        self.random = drew.unwrap_or(self.random);
        let beacon = turn.lights.and_then(|lights| lights.beacon);
        self.turns.push(TurnResult {
            drew,
            colours: beacon.map(|_| ShownColours::Beacon).into_iter().collect(),
            ..TurnResult::quiet(at)
        });
    }
}

impl StationActors {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            head: None,
            rest: Vec::new(),
        }
    }

    fn first_behind_head(&self) -> usize {
        usize::from(self.head.is_some())
    }

    fn warning_takes_his_place(&mut self, start: &FrameStart) {
        if start.warning_ready && self.head == Some(HeadActor::Ridley) {
            self.head = Some(HeadActor::Warning);
        }
    }

    fn blocking(&self) -> Vec<ActorPosition> {
        let first = self.first_behind_head();
        self.rest
            .iter()
            .enumerate()
            .filter(|(_, actor)| match actor {
                RoomActor::Door(door) => door.kind != DoorKind::GetawayWall && door.phase.solid(),
                RoomActor::Vent => false,
            })
            .map(|(index, _)| ActorPosition(first.saturating_add(index)))
            .collect()
    }

    pub fn take_turns(
        &mut self,
        start: &FrameStart,
        own: &mut impl OwnTurns,
        next_random: impl FnOnce(u16) -> u16,
        rules: &Rules,
    ) -> ActorsFrame {
        self.warning_takes_his_place(start);
        let blocking = self.blocking();
        let actors_before = self.rest.len();
        let mut frame = TurnsSoFar {
            progress: start.progress,
            random: start.random,
            draw: Some(next_random),
            shake: None,
            hit: None,
            goal: None,
            flyby: None,
            turns: Vec::new(),
        };
        match self.head {
            Some(HeadActor::Ridley) => frame.ridley(own.ridley(), &mut self.rest, start),
            Some(HeadActor::Warning) => frame.warning(own.warning()),
            Some(HeadActor::Overlay) => frame.overlay(&own.overlay()),
            None => {}
        }
        let first = self.first_behind_head();
        for (index, actor) in self.rest.iter_mut().take(actors_before).enumerate() {
            let at = ActorPosition(first.saturating_add(index));
            match actor {
                RoomActor::Door(door) => *door = frame.door(at, *door, start, rules),
                RoomActor::Vent => frame.vent(at, own.vent(at), start),
            }
        }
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

    pub fn leave(&mut self, clearing: Clearing) {
        let leaving = match clearing {
            Clearing::Whole => {
                *self = Self::empty();
                return;
            }
            Clearing::Leave(0) => return,
            Clearing::Leave(leaving) => leaving,
        };
        let head_left = self.head.take().is_some();
        let from_rest = leaving
            .saturating_sub(usize::from(head_left))
            .min(self.rest.len());
        self.rest.drain(..from_rest);
    }

    pub(crate) fn join(&mut self, placed: Self) {
        if self.head.is_none() && self.rest.is_empty() {
            self.head = placed.head;
        }
        self.rest.extend(placed.rest);
    }

    #[must_use]
    pub fn arrive(
        &mut self,
        placed: Self,
        ridley_stage: Option<Stage>,
        progress: StationProgress,
    ) -> StationProgress {
        let ridley_placed = placed.head == Some(HeadActor::Ridley);
        self.join(placed);
        ridley_stage
            .filter(|_| ridley_placed)
            .map_or(progress, |stage| StationProgress { stage, ..progress })
    }
}
