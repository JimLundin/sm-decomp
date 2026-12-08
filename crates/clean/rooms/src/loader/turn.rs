use actors::ceres::{Stage, StationProgress};
use actors::{FamiliesAnswer, Population};
use camera::ViewPosition;
use enum_map::Enum;
use render::{Colour, ColourOwner, OwnerSets, Palette, Palettes};
use serde::Deserialize;
use session::progress::Progress;
use shared_random::RandomSequence;
use tilemap::{PackedSlopes, Places, RoomContent};
use types::{Area, BossKind, DoorwayId, Pair, Position, Set};

use crate::doors::{Activity, DoorCell, RoomCall};
use crate::landing_load::LoadPhase;
use crate::loader::content::{
    DoorwayPlan, LoaderContent, RoomPlan, TilePatchId, Tileset, TilesetId, VersionPlan,
    VersionSetup,
};
use crate::loader::request::{RoomLoadRefusal, RoomLoadRequest};
use crate::loader::resolve::{
    BuiltRoom, ContentsColours, RoomAndEntrance, contents_colours, doorway, refuse_if, tileset,
    version_plan,
};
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
    pub owner_sets: &'c OwnerSets,
    pub run: &'c Progress,
    pub stage: Stage,
    pub passage_runs: Set<Activity>,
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
    Population(Population),
}

const HUD_MAP_ROW_SHIFT: i32 = 1;
const BLOCKS_PER_SCREEN: u16 = 16;
const CERES_RIDLEY: (Area, BossKind) = (Area::Ceres, BossKind::MainBoss);

impl PlayRoom<'_> {
    fn lay_out(&mut self, built: BuiltRoom, version: &VersionPlan) {
        self.blocks.cells = built.cells;
        self.blocks.start_screens(built.size, &version.screens);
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

impl LoadTurn<'_> {
    fn station_progress(&self) -> StationProgress {
        let (area, boss) = CERES_RIDLEY;
        StationProgress {
            stage: self.stage,
            ridley_beaten: self.run.defeated[area][boss],
        }
    }

    fn with_colours_laid<'o>(
        &self,
        palette: &Palette,
        lays: impl IntoIterator<Item = (ColourOwner, &'o [Colour])>,
    ) -> Result<Palette, RoomLoadRefusal> {
        let mut laid = palette.clone();
        for (owner, colours) in lays {
            laid.lay(self.owner_sets, owner, colours)
                .map_err(RoomLoadRefusal::UnknownColourOwner)?;
        }
        Ok(laid)
    }
}

impl RoomLoadState {
    pub fn turn(
        &mut self,
        room: &mut PlayRoom<'_>,
        turn: &LoadTurn<'_>,
    ) -> Result<Vec<RoomLoadEvent>, RoomLoadRefusal> {
        let mut loading = Loading {
            turn,
            room,
            events: Vec::new(),
        };
        if let Some(ready) = loading.ready_after_turn(self.kind, self.ready)? {
            self.ready = ready;
        }
        Ok(loading.events)
    }
}

const fn awaiting(destination: RoomVersion) -> LoadReady {
    LoadReady::Contents {
        destination,
        families: FamiliesStand::Awaited,
    }
}

struct Loading<'t, 'c, 'r, 'w> {
    turn: &'t LoadTurn<'c>,
    room: &'r mut PlayRoom<'w>,
    events: Vec<RoomLoadEvent>,
}

struct Contents<'c> {
    plan: &'c VersionPlan,
    entered: Option<&'c DoorwayPlan>,
    colours: ContentsColours<'c>,
}

impl Loading<'_, '_, '_, '_> {
    fn ready_after_turn(
        &mut self,
        kind: LoadKind,
        ready: LoadReady,
    ) -> Result<Option<LoadReady>, RoomLoadRefusal> {
        let next = match (kind, ready, self.turn.cue) {
            (
                _,
                LoadReady::Contents {
                    destination,
                    families: FamiliesStand::Awaited,
                },
                _,
            ) => return self.families_answered(destination),
            (LoadKind::Passage(held), LoadReady::Nothing, LoadCue::Call(RoomCall::LeaveRoom)) => {
                self.leave_room(held)?
            }
            (
                LoadKind::Passage(held),
                LoadReady::LinesGone,
                LoadCue::Call(RoomCall::BuildRoom(named)),
            ) => self.build_room(held, named)?,
            (
                LoadKind::Passage(_),
                LoadReady::RoomBuilt(destination),
                LoadCue::Call(RoomCall::FetchTiles),
            ) => self.fetch_tiles(destination)?,
            (
                LoadKind::Passage(held),
                LoadReady::Tiles(destination),
                LoadCue::Call(RoomCall::FetchContents),
            ) => self.fetch_contents(held, destination)?,
            (LoadKind::Start(request), LoadReady::Nothing, LoadCue::Preface(LoadPhase::Ready)) => {
                self.start(request)?
            }
            _ => return Ok(None),
        };
        Ok(Some(next))
    }

    fn leave_room(&mut self, held: DoorwayId) -> Result<LoadReady, RoomLoadRefusal> {
        let content = self.turn.content;
        RoomAndEntrance::through(doorway(content, held)?, content)?;
        self.let_go_lines();
        Ok(LoadReady::LinesGone)
    }

    fn build_room(
        &mut self,
        held: DoorwayId,
        named: DoorwayId,
    ) -> Result<LoadReady, RoomLoadRefusal> {
        let turn = self.turn;
        let entered = doorway(turn.content, held)?;
        refuse_if(named != held, RoomLoadRefusal::OtherDoorway)?;
        let entering = RoomAndEntrance::through(entered, turn.content)?;
        let chosen = entering.choose(turn.content, turn.owner_sets, turn.run)?;
        self.build(&entering, chosen.built, chosen.plan);
        Ok(LoadReady::RoomBuilt(chosen.destination))
    }

    fn fetch_tiles(&mut self, destination: RoomVersion) -> Result<LoadReady, RoomLoadRefusal> {
        let content = self.turn.content;
        let plan = version_plan(content, destination)?;
        self.room.palettes.target = self.goal_with_tile_colours(tileset(content, plan)?)?;
        self.uploads(plan);
        Ok(LoadReady::Tiles(destination))
    }

    fn fetch_contents(
        &mut self,
        held: DoorwayId,
        destination: RoomVersion,
    ) -> Result<LoadReady, RoomLoadRefusal> {
        let turn = self.turn;
        let (_, entered) = doorway(turn.content, held)?;
        let plan = version_plan(turn.content, destination)?;
        let colours = contents_colours(turn.content, plan, turn.owner_sets, turn.run)?;
        let contents = Contents {
            plan,
            entered: Some(entered),
            colours,
        };
        let (target, current) =
            self.contents_palettes(&contents.colours, &self.room.palettes.target)?;
        self.lay_contents(&contents, LoadKind::Passage(held), target, current);
        Ok(awaiting(destination))
    }

    fn start(&mut self, request: RoomLoadRequest) -> Result<LoadReady, RoomLoadRefusal> {
        let turn = self.turn;
        let entering = RoomAndEntrance::start(request, turn.content)?;
        let chosen = entering.choose(turn.content, turn.owner_sets, turn.run)?;
        let contents = Contents {
            plan: chosen.plan,
            entered: entering.doorway.map(|(_, entered)| entered),
            colours: chosen.colours,
        };
        let tiles = self.goal_with_tile_colours(chosen.tileset)?;
        let (target, current) = self.contents_palettes(&contents.colours, &tiles)?;
        self.let_go_lines();
        self.build(&entering, chosen.built, chosen.plan);
        self.uploads(chosen.plan);
        self.lay_contents(&contents, LoadKind::Start(request), target, current);
        Ok(awaiting(chosen.destination))
    }

    fn families_answered(
        &mut self,
        destination: RoomVersion,
    ) -> Result<Option<LoadReady>, RoomLoadRefusal> {
        let Some(answer) = &self.turn.answer else {
            return Ok(None);
        };
        self.lay_families_colours(answer)?;
        Ok(Some(LoadReady::Contents {
            destination,
            families: FamiliesStand::Answered,
        }))
    }

    fn let_go_lines(&mut self) {
        *self.room.view = split_ended(*self.room.view);
        self.events
            .push(RoomLoadEvent::LetGo(Belonging::LineEffects));
    }

    fn build(&mut self, entering: &RoomAndEntrance<'_>, built: BuiltRoom, plan: &VersionPlan) {
        *self.room.view = affine_off(*self.room.view);
        self.room.lay_out(built, plan);
        self.events.push(RoomLoadEvent::RoomBuilt);
        if let Some(place) = entering.place {
            self.events.push(RoomLoadEvent::StartPlaced {
                her: place.her,
                view: place.view,
            });
        }
        self.room.map_room(entering.room);
    }

    fn goal_with_tile_colours(&self, tileset: &Tileset) -> Result<Palette, RoomLoadRefusal> {
        let colours = tileset.colours.set_after_set();
        self.turn.with_colours_laid(
            &self.room.palettes.target,
            [(ColourOwner::Tiles, colours.as_slice())],
        )
    }

    fn uploads(&mut self, plan: &VersionPlan) {
        self.events.push(RoomLoadEvent::Uploads {
            tileset: plan.tileset,
            patches: plan.patches.clone(),
        });
    }

    fn contents_palettes(
        &self,
        colours: &ContentsColours<'_>,
        target: &Palette,
    ) -> Result<(Palette, Palette), RoomLoadRefusal> {
        let her = &self.turn.content.her;
        let beam = (ColourOwner::Beam, colours.beam.0.as_slice());
        let ahead = [
            beam,
            (ColourOwner::Flashing, her.flashing.0.as_slice()),
            (ColourOwner::Common, her.common.0.as_slice()),
        ];
        let species = colours
            .species
            .iter()
            .map(|&(owner, colours)| (owner, colours.0.as_slice()));
        let target = self
            .turn
            .with_colours_laid(target, ahead.into_iter().chain(species))?;
        let current = self
            .turn
            .with_colours_laid(&self.room.palettes.current, [beam])?;
        Ok((target, current))
    }

    fn lay_contents(
        &mut self,
        contents: &Contents<'_>,
        kind: LoadKind,
        target: Palette,
        current: Palette,
    ) {
        self.let_go_rest();
        self.set_up(contents, kind);
        *self.room.palettes = Palettes { current, target };
        self.give_population(contents.plan);
    }

    fn let_go_rest(&mut self) {
        self.room.blocks.places = Places::default();
        self.events
            .extend(GO_WITH_THE_REST.map(RoomLoadEvent::LetGo));
    }

    fn set_up(&mut self, contents: &Contents<'_>, kind: LoadKind) {
        let version = contents.plan;
        let room = &mut *self.room;
        room.blocks.lay_placements(&version.placements);
        if let Some(entered) = contents.entered {
            *room.view = after_door_setup(*room.view, entered.rule);
        }
        let first_turn = match kind {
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
        if let LoadKind::Passage(doorway) = kind {
            self.events.push(RoomLoadEvent::CapBehindHer(doorway));
        }
    }

    fn give_population(&mut self, plan: &VersionPlan) {
        self.events.push(RoomLoadEvent::Population(Population {
            entries: plan.population.clone(),
            station: self.turn.station_progress(),
            random: self.room.random.number,
        }));
    }

    fn lay_families_colours(&mut self, answer: &FamiliesAnswer) -> Result<(), RoomLoadRefusal> {
        let FamiliesAnswer::Reply(reply) = answer else {
            return Err(RoomLoadRefusal::FamilyUnsupported);
        };
        let turn = self.turn;
        let suit = turn
            .content
            .her
            .suits
            .worn(&turn.run.inventory.items_switched_on);
        let runs = reply
            .colours
            .iter()
            .map(|run| (run.over, run.colours.as_slice()));
        let suit = (ColourOwner::Suit, suit.0.as_slice());
        self.room.palettes.target =
            turn.with_colours_laid(&self.room.palettes.target, runs.chain([suit]))?;
        self.room.random.number = reply.random;
        Ok(())
    }
}
