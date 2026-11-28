//! The station's actors together: who takes a turn each frame and in what order, what a later
//! turn sees of an earlier one, the frame's one hit, the boxes that stop her, and the actors
//! joining, leaving and arriving with the rooms.
//!
//! The station runs each door's turn itself. Every other actor's turn is its own entries'
//! work: the caller runs it when the station asks ([`OwnTurns`]) and hands back what it gives,
//! and the station places that result among the turns. The answer ([`ActorsFrame`]) lists the
//! turns' results in turn order, so the engine carries them out in that order and decides
//! none of its own.

use serde::{Deserialize, Serialize};
use types::ceres_getaway::OutOfTheWay;
use types::quake::QuakeRequest;
use types::{Hit, Pair, Px};

use crate::door::{CeresDoor, DoorKind, OpeningSound};
use crate::inputs::Inputs;
use crate::rules::Rules;
use crate::shaft_overlay::OverlayTurn;
use crate::station::{DoorColours, ShakeStart, Stage};
use crate::tail::TAIL_DAMAGE;

/// `FirstTouchWins`: a puff's touch is worth no energy, though it still throws her back.
const PUFF_WORTH: u16 = 0;

/// The actor at the head of the room's list: the one actor whose turn comes first and whose
/// result the caller hands the station. Listed alphabetically; the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadActor {
    /// The shaft's overlay, with its beacon and its rumble.
    Overlay,
    /// Ceres Ridley, in his room.
    Ridley,
    /// The self-destruct warning, in his place once his flyby is over.
    Warning,
}

/// An actor behind the head: a door, which the station runs, or a vent, whose turn the caller
/// runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomActor {
    /// A Ceres door of any kind, the getaway's walls included, in the state it holds.
    Door(CeresDoor),
    /// One of the escape's steam vents.
    Vent,
}

/// The room's actors, in the room's order: the state a caller holds from one frame to the next.
///
/// At most one Ridley, warning or overlay, and only at the head, which has a place of its own;
/// every other actor follows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationActors {
    /// The actor at the head, if the room has one.
    pub head: Option<HeadActor>,
    /// The actors behind the head, in the room's order.
    pub rest: Vec<RoomActor>,
}

/// An actor's place in the list as the frame starts, the head at 0: how the turns' results, the
/// frame's hit and the blocking boxes name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActorPosition(pub usize);

/// The station's stage and whether Ridley is beaten, which progress keeps and the turns may
/// change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationProgress {
    /// The station's stage.
    pub stage: Stage,
    /// Whether the station's boss counts as beaten.
    pub ridley_beaten: bool,
}

/// `FirstTouchWins`: whether she is there for an actor's touch to hurt. Listed alphabetically;
/// the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerPresence {
    /// During a door's passage: no touch hurts her.
    InPassage,
    /// In the room, where a touch can hurt her.
    InTheRoom,
}

/// What the frame gives the actors as it starts, before any actor's turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameStart {
    /// Where she was at the end of the last frame, as the doors read her (`SheIsNear`).
    pub her: Pair<Px>,
    /// Whether a touch can hurt her this frame.
    pub presence: HerPresence,
    /// The stage and whether Ridley is beaten, as the frame starts (progress).
    pub progress: StationProgress,
    /// How many frames the screen's shake has left as the frame starts (the room's quake).
    pub shake_frames_left: u16,
    /// The frame's random number as the actors start their turns.
    pub random: u16,
    /// Whether his getaway is `WarningReady` as the frame starts (`GetawayPass`).
    pub warning_ready: bool,
}

impl FrameStart {
    /// `FirstTouchWins`: whether a touch can hurt her: not during a door's passage.
    const fn she_can_be_touched(&self) -> bool {
        matches!(self.presence, HerPresence::InTheRoom)
    }
}

/// One of the colour sets Ridley's turn shows. Listed in the order his entries name them; the
/// order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RidleyColours {
    /// The baby's set, on its whole palette (`BabyCries`).
    Baby,
    /// His eye's set, on colours 12 to 14 of the palette he is drawn in (`EyeFadesIn`).
    Eye,
    /// His body's set, on colours 1 to 11 of the palette he is drawn in and of his second
    /// (`BodyFadesIn`).
    Body,
    /// The getaway's body colours (`GetawayBackdrop`).
    GetawayBody,
    /// The getaway's walls, in the background (`GetawayBackdrop`).
    GetawayWalls,
    /// The getaway's walls, among the sprites (`GetawayBackdrop`).
    GetawaySpriteWalls,
    /// The flyby's body colours (`GetawayPicture`), which a flyby turn selects.
    FlybyBody,
}

/// A colour set a turn shows: it reaches the screen that turn (`ColoursTogether`). The colours
/// themselves are in the actor's own result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownColours {
    /// One of Ridley's sets.
    Ridley(RidleyColours),
    /// The beacon's set (`BeaconCycles`).
    Beacon,
    /// The warning's glow (`WarningGlow`).
    Glow,
}

/// The two walls his getaway puts up (`GetawayBackdrop`), each as its placing leaves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedWalls {
    /// The wall at his room's left side.
    pub left: CeresDoor,
    /// The wall at his room's right side.
    pub right: CeresDoor,
}

/// What a flyby turn asks of the others, all of it after her moves (`FlybyEffects`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlybyRequests {
    /// The push aside for her movement (`GetawayPass`).
    pub push: Option<OutOfTheWay>,
    /// The shake for the room's quake (`GetawayPass`).
    pub shake: Option<QuakeRequest>,
    /// Whether the turn selects the picture's body colours (`GetawayPicture`).
    pub body_colours: bool,
}

/// What his own entries give for his turn, as the station reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RidleyTurn {
    /// The shake he starts meeting his room's side fast (`Flies`).
    pub shake: Option<ShakeStart>,
    /// His tail's touch on her, with its side and push (`TailHits`).
    pub touch: Option<Hit>,
    /// The stage his getaway sets (`GetawayPass`).
    pub stage: Option<Stage>,
    /// The walls placed as his coast ends (`GetawayBackdrop`).
    pub walls: Option<PlacedWalls>,
    /// The colour sets he shows, in the order his entries give them.
    pub colours: Vec<RidleyColours>,
    /// A flyby turn's requests (`GetawayPass`, `GetawayPicture`).
    pub flyby: Option<FlybyRequests>,
}

/// What the warning's own entries give for its turn, as the station reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningTurn {
    /// Whether it starts the escape (`WarningEnds`).
    pub starts_escape: bool,
    /// Whether it shows the glow's colours (`WarningGlow`).
    pub glow: bool,
}

/// What a vent's own entries give for its turn: its puff's touch on her, if any
/// (`PuffTouches`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VentTurn {
    /// The touch, with its side and push.
    pub touch: Option<Hit>,
}

/// The turns the station doesn't run itself. When an actor's turn comes, the station asks the
/// caller for it; the caller runs that actor's own entries and answers with what they give.
pub trait OwnTurns {
    /// Ridley's turn, from his own state and what the frame gives every actor alike.
    fn ridley(&mut self) -> RidleyTurn;
    /// The warning's turn, from wherever it stands; from `WarningReady` on the frame it takes
    /// his place.
    fn warning(&mut self) -> WarningTurn;
    /// The overlay's turn. A burst reads the number the station's draw returns
    /// (`BurstDrawsFirst`): the caller hands it that number, the frame's next, without
    /// advancing the sequence, which the station does.
    fn overlay(&mut self) -> OverlayTurn;
    /// The turn of the vent at this position.
    fn vent(&mut self, at: ActorPosition) -> VentTurn;
}

/// What a door's turn read and asked for, beyond the shake it started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorTurn {
    /// The shake's frames left it read (`ShakesInOrder`).
    pub shake_frames_left: u16,
    /// The opening sound, if its run asked for it (`Opening`).
    pub sound: Option<OpeningSound>,
}

/// One turn's result: what it did that a later turn or the engine acts on. A door's phase and
/// wait after its turn are in the list, not here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnResult {
    /// The actor that took the turn.
    pub at: ActorPosition,
    /// The shake it started.
    pub shake: Option<ShakeStart>,
    /// The number its draw returned (`BurstDrawsFirst`).
    pub drew: Option<u16>,
    /// The stage it set (`StageAsLeft`).
    pub stage: Option<Stage>,
    /// Whether it set Ridley beaten (`StageAsLeft`).
    pub beats_ridley: bool,
    /// Whether its touch became the frame's hit (`FirstTouchWins`).
    pub hit: bool,
    /// The walls it placed (`WallsJoin`).
    pub placed: Option<PlacedWalls>,
    /// The colour sets it showed, in order (`ColoursTogether`).
    pub colours: Vec<ShownColours>,
    /// A door's turn: what it read and asked for.
    pub door: Option<DoorTurn>,
}

impl TurnResult {
    /// A turn that did nothing a later turn or the engine acts on.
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
        }
    }
}

/// A shake under way after the turns, with the actor that started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeUnderWay {
    /// The shake.
    pub start: ShakeStart,
    /// The actor that started it.
    pub by: ActorPosition,
}

/// The frame's one hit (`FirstTouchWins`), for her health and her movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHit {
    /// The shared hit, with its side and push.
    pub hit: Hit,
    /// Its worth, in whole energy: his tail's 15, a puff's 0.
    pub worth: u16,
    /// The actor it came from.
    pub by: ActorPosition,
}

/// What one frame of the actors' turns answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorsFrame {
    /// The turns' results, in turn order, one per actor that took a turn.
    pub turns: Vec<TurnResult>,
    /// The last shake an actor started this frame; none when none started, and the shake the
    /// frame began with goes on (`ShakesInOrder`).
    pub shake: Option<ShakeUnderWay>,
    /// The frame's one hit (`FirstTouchWins`).
    pub hit: Option<FrameHit>,
    /// The actors whose boxes her motion meets this frame, in the room's order
    /// (`SolidAsTheFrameBegan`).
    pub blocking: Vec<ActorPosition>,
    /// The walls' colours for the fade's goal, on the turn they are placed (`ColoursTogether`).
    pub goal: Option<DoorColours>,
    /// A flyby turn's requests, which take effect after her moves (`FlybyEffects`).
    pub flyby: Option<FlybyRequests>,
    /// The stage and whether Ridley is beaten, as the turns leave them (`StageAsLeft`).
    pub progress: StationProgress,
    /// The random number after the turns (`BurstDrawsFirst`).
    pub random: u16,
}

impl ActorsFrame {
    /// `ColoursTogether`: the colour sets the turns show, in turn order.
    pub fn colours(&self) -> impl Iterator<Item = ShownColours> + '_ {
        self.turns
            .iter()
            .flat_map(|turn| turn.colours.iter().copied())
    }
}

/// How far room loading has got clearing the old room at one step of a door's passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clearing {
    /// The next this many actors from the front of the list leave.
    Leave(usize),
    /// Every actor left leaves.
    Whole,
}

/// The frame as its turns have left it so far: what a later turn reads of the earlier ones.
struct TurnsSoFar<D> {
    /// `StageAsLeft`: the stage and whether Ridley is beaten.
    progress: StationProgress,
    /// `BurstDrawsFirst`: the random number.
    random: u16,
    /// `BurstDrawsFirst`: the sequence's step, until the one draw makes it.
    draw: Option<D>,
    /// `ShakesInOrder`: the last shake started.
    shake: Option<ShakeUnderWay>,
    /// `FirstTouchWins`: the first touch.
    hit: Option<FrameHit>,
    /// `ColoursTogether`: the walls' colours for the fade's goal.
    goal: Option<DoorColours>,
    /// `FlybyEffects`: a flyby turn's requests.
    flyby: Option<FlybyRequests>,
    /// The results so far, in turn order.
    turns: Vec<TurnResult>,
}

impl<D: FnOnce(u16) -> u16> TurnsSoFar<D> {
    /// `ShakesInOrder`: the shake's frames left a door reads: the length of the last shake an
    /// earlier turn started, or else the frames left as the frame started.
    fn shake_frames_left(&self, start: &FrameStart) -> u16 {
        self.shake.map_or(start.shake_frames_left, |under_way| {
            under_way.start.shake.length
        })
    }

    /// `ShakesInOrder`: a shake a turn starts replaces any under way.
    const fn shake_started(&mut self, at: ActorPosition, shake: Option<ShakeStart>) {
        if let Some(start) = shake {
            self.shake = Some(ShakeUnderWay { start, by: at });
        }
    }

    /// `FirstTouchWins`: a touch is the frame's hit when she can be touched and no earlier
    /// turn's touch was; it answers whether it became the hit.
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

    /// A door's turn: it reads the shake, the number, the stage and whether Ridley is beaten as
    /// the earlier turns leave them (`ShakesInOrder`, `BurstDrawsFirst`, `StageAsLeft`).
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

    /// A vent's turn: only its touch matters to the others (`FirstTouchWins`).
    fn vent(&mut self, at: ActorPosition, turn: VentTurn, start: &FrameStart) {
        let hit = self.touched(at, turn.touch, PUFF_WORTH, start);
        self.turns.push(TurnResult {
            hit,
            ..TurnResult::quiet(at)
        });
    }

    /// Ridley's turn, at the head. `WallsJoin`: the walls he places join the end of the list,
    /// the left wall first, and their colours go to the fade's goal by the stage as his turn
    /// leaves it (`ColoursTogether`).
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

    /// The warning's turn, at the head. `StageAsLeft`: starting the escape sets `Escape` and
    /// Ridley beaten for every later turn.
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

    /// The overlay's turn, at the head. `BurstDrawsFirst`: a burst makes the frame's one draw,
    /// and every later door reads the number it returns.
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
    /// A room with no actors: the list once the old room is cleared, before the next room's
    /// first actors arrive.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            head: None,
            rest: Vec::new(),
        }
    }

    /// The position of the first actor behind the head.
    fn first_behind_head(&self) -> usize {
        usize::from(self.head.is_some())
    }

    /// `WarningTakesHisPlace`: at the head, Ridley whose getaway is `WarningReady` as the frame
    /// starts gives the head to the warning, for good.
    fn warning_takes_his_place(&mut self, start: &FrameStart) {
        if start.warning_ready && self.head == Some(HeadActor::Ridley) {
            self.head = Some(HeadActor::Warning);
        }
    }

    /// `SolidAsTheFrameBegan`: which actors stop her motion this frame, in the room's order:
    /// each door whose phase as the frame begins is solid, but for the getaway's walls, which
    /// never stop her.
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

    /// `ActorsTakeTurns`: on a frame the actors run, each actor in the list as the frame starts
    /// takes one turn, from the head to the last, and the list keeps what the doors' turns
    /// leave. On a frame they don't run, don't call it: nothing of any actor changes.
    ///
    /// `ShakesInOrder`, `BurstDrawsFirst`, `StageAsLeft`: each turn reads the shake, the number
    /// and the stage as the earlier ones leave them. `FirstTouchWins`: the first touch is the
    /// frame's hit. `SolidAsTheFrameBegan`: the blocking boxes are those of the frame's start.
    /// `WallsJoin`: walls placed this frame take their first turn on the next.
    ///
    /// `next_random` is the random sequence's step, the number after the one it is given; the
    /// overlay's burst makes it once, the only advance of the sequence for the burst.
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

    /// `ActorsLeave`: at a step of a door's passage, the actors room loading clears leave from
    /// the front of the list, the head first; the rest stay as they were, in their order. The
    /// stage and whether Ridley is beaten stay as they were.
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

    /// `ActorsArrive`: at a step of a door's passage, the actors room loading places join the
    /// end of the list, in the next room's order. Room loading places the next room's first
    /// actors only once the old room is clear, so a head among them takes the head; behind
    /// other actors a head has no place, and joins nowhere.
    ///
    /// Placing Ridley sets the stage his placing gives (`RidleyPlaced`), when it gives one;
    /// otherwise the stage and whether Ridley is beaten stay as they were.
    #[must_use]
    pub fn arrive(
        &mut self,
        placed: Self,
        ridley_stage: Option<Stage>,
        progress: StationProgress,
    ) -> StationProgress {
        let ridley_placed = placed.head == Some(HeadActor::Ridley);
        if self.head.is_none() && self.rest.is_empty() {
            self.head = placed.head;
        }
        self.rest.extend(placed.rest);
        ridley_stage
            .filter(|_| ridley_placed)
            .map_or(progress, |stage| StationProgress { stage, ..progress })
    }
}
