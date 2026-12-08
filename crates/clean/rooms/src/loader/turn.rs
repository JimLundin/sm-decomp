use actors::ceres::{Stage, StationProgress};
use actors::{Clearing, FamiliesAnswer, Population};
use camera::ViewPosition;
use enum_map::Enum;
use render::{ColourInRow, ColourOwner, OwnerSets, Palette, Palettes, RowColours};
use serde::Deserialize;
use session::progress::Progress;
use shared_random::RandomSequence;
use tilemap::{PackedSlopes, Places, RoomContent};
use types::{Area, BossKind, DoorwayId, Pair, Position, Set};

use crate::doors::{Activity, DoorCell, RoomCall};
use crate::landing_load::LoadPhase;
use crate::loader::content::{
    LoaderContent, RoomPlan, TilePatchId, TilesetId, VersionPlan, VersionSetup,
};
use crate::loader::request::RoomLoadRefusal;
use crate::loader::resolve::{BuiltRoom, Resolved, RoomAndEntrance, doorway, refuse_if};
use crate::loader::state::{FamiliesStand, LoadKind, LoadReady, RoomLoadState, RoomVersion};
use crate::shaft_entry::door::{FirstBlockScriptTurn, RoomSetup, start_room_setup};
use crate::shaft_entry::state::RoomView;
use crate::shaft_entry::view::{affine_off, after_door_setup, split_ended};

#[derive(Debug)]
pub struct PlayRoom<'w> {
    pub blocks: &'w mut tilemap::State,
    pub blocks_content: &'w mut RoomContent,
    pub packed_slopes: &'w mut PackedSlopes,
    pub door_cells: &'w mut Vec<DoorCell>,
    pub view: &'w mut RoomView,
    pub camera: &'w mut camera::Room,
    pub map: &'w mut hud::Room,
    pub area: &'w mut Area,
    pub palettes: &'w mut Palettes,
    pub random: &'w mut RandomSequence,
}

/// What a turn comes with: one of the passage's calls, a start's preface, or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadCue {
    Call(RoomCall),
    Preface(LoadPhase),
    Frame,
}

#[derive(Clone, Debug)]
pub struct LoadTurn<'c> {
    pub cue: LoadCue,
    pub content: &'c LoaderContent,
    /// Which set each colour owner takes: `render`'s content.
    pub owner_sets: &'c OwnerSets,
    pub run: &'c Progress,
    pub stage: Stage,
    pub passage_runs: Set<Activity>,
    /// The families' answer to the population, once it has come.
    pub answer: Option<FamiliesAnswer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Deserialize)]
pub enum Belonging {
    AnimatedTiles,
    BlockPlaces,
    ColourEffects,
    LineEffects,
    Projectiles,
    Shots,
}

const GO_WITH_THE_REST: [Belonging; 5] = [
    Belonging::AnimatedTiles,
    Belonging::BlockPlaces,
    Belonging::ColourEffects,
    Belonging::Projectiles,
    Belonging::Shots,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomLoadEvent {
    LetGo(Belonging),
    RoomBuilt,
    StartPlaced {
        her: Position,
        view: ViewPosition,
    },
    Uploads {
        tileset: TilesetId,
        patches: Vec<TilePatchId>,
    },
    SetUp(RoomSetup),
    CapBehindHer(DoorwayId),
    Clearing(Clearing),
    Population(Population),
}

const HUD_MAP_ROW_SHIFT: i32 = 1;
const BLOCKS_PER_SCREEN: u16 = 16;
const CERES_RIDLEY: (Area, BossKind) = (Area::Ceres, BossKind::MainBoss);

/// What a turn makes ready: the call the passage's course awaits, a start whole, or the
/// families' answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Readying {
    LeaveRoom,
    Choosing(ChoosingTurn),
    Chosen(RoomVersion, ChosenTurn),
}

/// A turn that chooses the version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChoosingTurn {
    BuildRoom,
    Start,
}

/// A turn after the version is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChosenTurn {
    FetchTiles,
    FetchContents,
    Answer,
}

impl PlayRoom<'_> {
    fn lay_out(&mut self, built: BuiltRoom, version: &VersionPlan) {
        self.blocks.cells = built.cells;
        self.blocks.start_screens(&built.screens);
        version.blocks.clone_into(self.blocks_content);
        version.slopes.clone_into(self.packed_slopes);
        *self.door_cells = built.door_cells;
        *self.camera = built.camera;
    }

    fn map_room(&mut self, plan: &RoomPlan) {
        *self.map = hud::Room {
            cell: Pair {
                x: plan.map_place.x,
                y: plan.map_place.y.saturating_add(HUD_MAP_ROW_SHIFT),
            },
            blocks: Pair {
                x: u16::from(plan.size.x).saturating_mul(BLOCKS_PER_SCREEN),
                y: u16::from(plan.size.y).saturating_mul(BLOCKS_PER_SCREEN),
            },
        };
        *self.area = plan.area;
    }
}

impl<'c> LoadTurn<'c> {
    /// `PassageLoad` and `StartLoad`: the turn's cue answers the call the load awaits, or the
    /// families answer; any other turn makes nothing ready.
    fn readying(&self, state: RoomLoadState) -> Option<Readying> {
        match (state.kind, state.ready, self.cue) {
            (
                _,
                LoadReady::Contents {
                    destination,
                    families: FamiliesStand::Awaited,
                },
                _,
            ) => self
                .answer
                .as_ref()
                .map(|_| Readying::Chosen(destination, ChosenTurn::Answer)),
            (LoadKind::Passage(_), LoadReady::Nothing, LoadCue::Call(RoomCall::LeaveRoom)) => {
                Some(Readying::LeaveRoom)
            }
            (LoadKind::Passage(_), LoadReady::LinesGone, LoadCue::Call(RoomCall::BuildRoom(_))) => {
                Some(Readying::Choosing(ChoosingTurn::BuildRoom))
            }
            (
                LoadKind::Passage(_),
                LoadReady::RoomBuilt(destination),
                LoadCue::Call(RoomCall::FetchTiles),
            ) => Some(Readying::Chosen(destination, ChosenTurn::FetchTiles)),
            (
                LoadKind::Passage(_),
                LoadReady::Tiles(destination),
                LoadCue::Call(RoomCall::FetchContents),
            ) => Some(Readying::Chosen(destination, ChosenTurn::FetchContents)),
            (LoadKind::Start(_), LoadReady::Nothing, LoadCue::Preface(LoadPhase::Ready)) => {
                Some(Readying::Choosing(ChoosingTurn::Start))
            }
            _ => None,
        }
    }

    fn room_and_entrance(
        &self,
        kind: LoadKind,
        readying: Readying,
    ) -> Result<RoomAndEntrance<'c>, RoomLoadRefusal> {
        match kind {
            LoadKind::Passage(id) => {
                let held = doorway(self.content, id)?;
                let other = readying == Readying::Choosing(ChoosingTurn::BuildRoom)
                    && self.cue != LoadCue::Call(RoomCall::BuildRoom(id));
                refuse_if(other, RoomLoadRefusal::OtherDoorway)?;
                RoomAndEntrance::through(held, self.content)
            }
            LoadKind::Start(request) => RoomAndEntrance::start(request, self.content),
        }
    }

    /// The run as the families read it, derived at the giving.
    fn station(&self) -> StationProgress {
        let (area, boss) = CERES_RIDLEY;
        StationProgress {
            stage: self.stage,
            ridley_beaten: self.run.defeated[area][boss],
        }
    }
}

impl RoomLoadState {
    /// One turn of the load. It checks what it can know before it makes anything ready, and a
    /// refused turn changes nothing (`RoomLoadRefuses`).
    pub fn turn(
        &mut self,
        room: &mut PlayRoom<'_>,
        turn: &LoadTurn<'_>,
    ) -> Result<Vec<RoomLoadEvent>, RoomLoadRefusal> {
        let Some(readying) = turn.readying(*self) else {
            return Ok(Vec::new());
        };
        let entering = turn.room_and_entrance(self.kind, readying)?;
        match readying {
            Readying::LeaveRoom => {
                let mut events = Vec::new();
                let_go_lines(room.view, &mut events);
                self.ready = LoadReady::LinesGone;
                Ok(events)
            }
            Readying::Choosing(choosing) => {
                let version = entering.version(turn.run);
                let destination = RoomVersion {
                    room: entering.room_id,
                    version,
                };
                let resolved = entering.resolve(version, turn.content, turn.run)?;
                let mut loader = Loader::new(turn, self.kind, entering, resolved, room);
                self.ready = loader.choosing(choosing, destination);
                Ok(loader.events)
            }
            Readying::Chosen(destination, chosen) => {
                let resolved = entering.resolve(destination.version, turn.content, turn.run)?;
                let mut loader = Loader::new(turn, self.kind, entering, resolved, room);
                self.ready = loader.chosen(chosen, destination)?;
                Ok(loader.events)
            }
        }
    }
}

const fn awaiting(destination: RoomVersion) -> LoadReady {
    LoadReady::Contents {
        destination,
        families: FamiliesStand::Awaited,
    }
}

fn let_go_lines(view: &mut RoomView, events: &mut Vec<RoomLoadEvent>) {
    *view = split_ended(*view);
    events.push(RoomLoadEvent::LetGo(Belonging::LineEffects));
}

struct Loader<'t, 'c, 'r, 'w> {
    turn: &'t LoadTurn<'c>,
    kind: LoadKind,
    entering: RoomAndEntrance<'c>,
    resolved: Resolved<'c>,
    room: &'r mut PlayRoom<'w>,
    events: Vec<RoomLoadEvent>,
}

impl<'t, 'c, 'r, 'w> Loader<'t, 'c, 'r, 'w> {
    const fn new(
        turn: &'t LoadTurn<'c>,
        kind: LoadKind,
        entering: RoomAndEntrance<'c>,
        resolved: Resolved<'c>,
        room: &'r mut PlayRoom<'w>,
    ) -> Self {
        Self {
            turn,
            kind,
            entering,
            resolved,
            room,
            events: Vec::new(),
        }
    }

    /// A passage's build call makes the room built; a start makes every part ready in one turn.
    fn choosing(&mut self, choosing: ChoosingTurn, destination: RoomVersion) -> LoadReady {
        match choosing {
            ChoosingTurn::BuildRoom => {
                self.build();
                LoadReady::RoomBuilt(destination)
            }
            ChoosingTurn::Start => {
                let_go_lines(self.room.view, &mut self.events);
                self.build();
                self.fetch_tiles();
                self.fetch_contents();
                awaiting(destination)
            }
        }
    }

    fn chosen(
        &mut self,
        chosen: ChosenTurn,
        destination: RoomVersion,
    ) -> Result<LoadReady, RoomLoadRefusal> {
        Ok(match chosen {
            ChosenTurn::FetchTiles => {
                self.fetch_tiles();
                LoadReady::Tiles(destination)
            }
            ChosenTurn::FetchContents => {
                self.fetch_contents();
                awaiting(destination)
            }
            ChosenTurn::Answer => {
                self.take_answer()?;
                LoadReady::Contents {
                    destination,
                    families: FamiliesStand::Answered,
                }
            }
        })
    }

    /// `RoomLoadResetsView`, `RoomLoadLaysOutCells` and `RoomLoadMapsRoom`.
    fn build(&mut self) {
        *self.room.view = affine_off(*self.room.view);
        self.room
            .lay_out(self.resolved.built.clone(), self.resolved.version);
        self.events.push(RoomLoadEvent::RoomBuilt);
        if let Some(place) = self.entering.place {
            self.events.push(RoomLoadEvent::StartPlaced {
                her: place.her,
                view: place.view,
            });
        }
        self.room.map_room(self.entering.room);
    }

    /// `RoomLoadFetchesTiles`: the colours the screen heads for take the tileset's.
    fn fetch_tiles(&mut self) {
        let colours: Vec<_> = self
            .resolved
            .tileset
            .colours
            .iter()
            .flat_map(|set| set.0)
            .collect();
        let target = &mut self.room.palettes.target;
        target.lay_owned(
            self.turn.owner_sets,
            ColourOwner::Tiles,
            ColourInRow::FIRST,
            &colours,
        );
        let version = self.resolved.version;
        self.events.push(RoomLoadEvent::Uploads {
            tileset: version.tileset,
            patches: version.patches.clone(),
        });
    }

    /// The contents, all on one turn. `RoomLoadAsksMusic` asks for nothing: the content holds
    /// no track yet.
    fn fetch_contents(&mut self) {
        self.let_go_rest();
        self.set_up();
        self.lay_colours();
        self.give_population();
    }

    /// `RoomLoadLetsGo`.
    fn let_go_rest(&mut self) {
        self.room.blocks.places = Places::default();
        self.events
            .extend(GO_WITH_THE_REST.map(RoomLoadEvent::LetGo));
    }

    /// `RoomLoadSetsUp`: the placements, then the entrance's rule, then the version's setup.
    fn set_up(&mut self) {
        let version = self.resolved.version;
        let room = &mut *self.room;
        room.blocks.lay_placements(&version.placements);
        if let Some((_, doorway)) = self.entering.doorway {
            *room.view = after_door_setup(*room.view, doorway.rule);
        }
        let first_turn = match self.kind {
            LoadKind::Passage(_) if self.turn.passage_runs[Activity::Blocks] => {
                FirstBlockScriptTurn::SameTurn
            }
            LoadKind::Passage(_) | LoadKind::Start(_) => FirstBlockScriptTurn::Later,
        };
        let setup = match version.setup {
            VersionSetup::Nothing => None,
            VersionSetup::Shaft { version, door_top } => {
                start_room_setup(version, door_top, &mut room.blocks.cells, first_turn)
            }
        };
        self.events.extend(setup.map(RoomLoadEvent::SetUp));
        if let LoadKind::Passage(doorway) = self.kind {
            self.events.push(RoomLoadEvent::CapBehindHer(doorway));
        }
    }

    /// `RoomLoadColours`, up to the families' answer: her beam's, which the screen shows at
    /// once as well, the flashing and common sprites', then each species' in the list's order.
    fn lay_colours(&mut self) {
        let sets = self.turn.owner_sets;
        let her = &self.turn.content.her;
        let Palettes { current, target } = &mut *self.room.palettes;
        lay_whole(target, sets, ColourOwner::Beam, self.resolved.beam);
        lay_whole(current, sets, ColourOwner::Beam, self.resolved.beam);
        lay_whole(target, sets, ColourOwner::Flashing, &her.flashing);
        lay_whole(target, sets, ColourOwner::Common, &her.common);
        for &(owner, colours) in &self.resolved.species {
            lay_whole(target, sets, owner, colours);
        }
    }

    /// `RoomLoadPlacesActors`: the old room's actors go whole, then the population is given
    /// once, whole, in its order, with the run and the shared random number.
    fn give_population(&mut self) {
        self.events.push(RoomLoadEvent::Clearing(Clearing::Whole));
        self.events.push(RoomLoadEvent::Population(Population {
            entries: self.resolved.version.population.clone(),
            station: self.turn.station(),
            random: self.room.random.number,
        }));
    }

    /// The families' answer: their reply's colours over the owners each names, in its order,
    /// then her suit's last, and the shared random number after their draws. `Unsupported`
    /// changes nothing.
    fn take_answer(&mut self) -> Result<(), RoomLoadRefusal> {
        let Some(FamiliesAnswer::Reply(reply)) = &self.turn.answer else {
            return Err(RoomLoadRefusal::FamilyUnsupported);
        };
        let sets = self.turn.owner_sets;
        let target = &mut self.room.palettes.target;
        for run in &reply.colours {
            target.lay_owned(sets, run.over, ColourInRow::FIRST_SEEN, &run.colours);
        }
        let suit = self
            .turn
            .content
            .her
            .suits
            .worn(&self.turn.run.inventory.items_switched_on);
        lay_whole(target, sets, ColourOwner::Suit, suit);
        self.room.random.number = reply.random;
        Ok(())
    }
}

fn lay_whole(palette: &mut Palette, sets: &OwnerSets, owner: ColourOwner, colours: &RowColours) {
    palette.lay_owned(sets, owner, ColourInRow::FIRST, &colours.0);
}
