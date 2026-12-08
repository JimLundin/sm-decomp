use actors::ceres::{Stage, StationProgress};
use actors::{ActorSlot, Clearing, FamiliesAnswer, Population, PopulationReply};
use camera::ViewPosition;
use enum_map::Enum;
use render::{BackgroundRow, ColourInRow, Palette, PaletteRow, Palettes, RowColours, SpriteRow};
use serde::Deserialize;
use session::progress::Progress;
use shared_random::RandomSequence;
use tilemap::{PackedSlopes, Places, RoomContent};
use types::program::{self, At, Cursor, Flow, Frames, Owner, Program, Step};
use types::{Area, BossKind, DoorwayId, Pair, Position, Set};

use crate::doors::{Activity, DoorCell, RoomCall};
use crate::landing_load::LoadPhase;
use crate::loader::content::{
    LoaderContent, RoomPlan, TilePatchId, TilesetId, VersionPlan, VersionSetup,
};
use crate::loader::request::{RoomLoadProgress, RoomLoadRefusal};
use crate::loader::resolve::{BuiltRoom, Resolved, RoomAndEntrance, doorway, refuse_if};
use crate::loader::script::{Awaited, RoomLoadStep, RoomLoading, script};
use crate::loader::state::{
    ActorsPart, ChosenLoad, LoadKind, LoadStands, RoomLoadState, RoomVersion,
};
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
    pub run: &'c Progress,
    pub stage: Stage,
    pub platform_progress: RoomLoadProgress,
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
    Clearing(Clearing),
    Population(Population),
}

const HUD_MAP_ROW_SHIFT: i32 = 1;
const BLOCKS_PER_SCREEN: u16 = 16;
const CERES_RIDLEY: (Area, BossKind) = (Area::Ceres, BossKind::MainBoss);

const FLASHING_COLOURS: u16 = 0;
const SUIT_COLOURS: u16 = 4;
const COMMON_SPRITES_COLOURS: u16 = 5;
const BEAM_COLOURS: u16 = 6;

const fn sprite_row<const ROW: u16>() -> PaletteRow {
    PaletteRow::Sprite(SpriteRow::of::<ROW>())
}
const TILESET_ROWS: PaletteRow = PaletteRow::Background(BackgroundRow::FIRST);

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
    fn answers(&self, awaited: Awaited, kind: LoadKind) -> bool {
        match (awaited, self.cue) {
            (Awaited::LeaveRoom, LoadCue::Call(RoomCall::LeaveRoom))
            | (Awaited::FetchTiles, LoadCue::Call(RoomCall::FetchTiles))
            | (Awaited::FetchContents, LoadCue::Call(RoomCall::FetchContents))
            | (Awaited::PrefaceReady, LoadCue::Preface(LoadPhase::Ready)) => true,
            (Awaited::BuildRoom, LoadCue::Call(RoomCall::BuildRoom(doorway))) => {
                kind == LoadKind::Passage(doorway)
            }
            _ => false,
        }
    }

    fn room_and_entrance(
        &self,
        kind: LoadKind,
        awaited: Option<Awaited>,
    ) -> Result<RoomAndEntrance<'c>, RoomLoadRefusal> {
        match kind {
            LoadKind::Passage(id) => {
                let held = doorway(self.content, id)?;
                let builds = matches!(self.cue, LoadCue::Call(RoomCall::BuildRoom(_)));
                let other = builds
                    && awaited == Some(Awaited::BuildRoom)
                    && !self.answers(Awaited::BuildRoom, kind);
                refuse_if(other, RoomLoadRefusal::OtherDoorway)?;
                RoomAndEntrance::through(held, self.content)
            }
            LoadKind::Start(request) => RoomAndEntrance::start(request, self.content),
        }
    }

    fn station(&self) -> StationProgress {
        let (area, boss) = CERES_RIDLEY;
        StationProgress {
            stage: self.stage,
            ridley_beaten: self.run.defeated[area][boss],
        }
    }
}

fn awaited_at(script: &Program<RoomLoading>, cursor: Cursor) -> Option<Awaited> {
    let At::Before(step) = cursor.at else {
        return None;
    };
    let Some(Step::Family(RoomLoadStep::Await(awaited))) = script.0.get(step.0) else {
        return None;
    };
    Some(*awaited)
}

impl RoomLoadState {
    pub fn turn(
        &mut self,
        room: &mut PlayRoom<'_>,
        turn: &LoadTurn<'_>,
    ) -> Result<Vec<RoomLoadEvent>, RoomLoadRefusal> {
        let script = script(self.kind);
        match self.stands {
            LoadStands::Done(_) => Ok(Vec::new()),
            LoadStands::Choosing(cursor) => self.choose(cursor, &script, room, turn),
            LoadStands::Loading(loading) => {
                let entering =
                    turn.room_and_entrance(self.kind, awaited_at(&script, loading.cursor))?;
                let resolved =
                    entering.resolve(loading.destination.version, turn.content, turn.run)?;
                let unsupported = loading.actors.awaiting_answer
                    && matches!(turn.answer, Some(FamiliesAnswer::Unsupported));
                refuse_if(unsupported, RoomLoadRefusal::FamilyUnsupported)?;
                let loader = Loader {
                    cue: Cue::new(turn, self.kind),
                    entering,
                    resolved,
                    room,
                    actors: loading.actors,
                    answer_taken: false,
                    events: Vec::new(),
                };
                Ok(self.go_on(loader, loading.cursor, loading.destination, &script))
            }
        }
    }

    fn choose(
        &mut self,
        cursor: Cursor,
        script: &Program<RoomLoading>,
        room: &mut PlayRoom<'_>,
        turn: &LoadTurn<'_>,
    ) -> Result<Vec<RoomLoadEvent>, RoomLoadRefusal> {
        let entering = turn.room_and_entrance(self.kind, awaited_at(script, cursor))?;
        let mut choosing = ChoiceWalk {
            cue: Cue::new(turn, self.kind),
            view: *room.view,
            events: Vec::new(),
            reached_choice: false,
        };
        let after = program::run(cursor, script, &mut choosing).after;
        let at_choice = match after {
            Some(at_choice) if choosing.reached_choice => at_choice,
            _ => {
                *room.view = choosing.view;
                self.stands = LoadStands::Choosing(after.unwrap_or(cursor));
                return Ok(choosing.events);
            }
        };
        let version = entering.version(turn.run);
        let resolved = entering.resolve(version, turn.content, turn.run)?;
        *room.view = choosing.view;
        let destination = RoomVersion {
            room: entering.room_id,
            version,
        };
        let loader = Loader {
            cue: choosing.cue,
            entering,
            resolved,
            room,
            actors: ActorsPart::NOT_BEGUN,
            answer_taken: false,
            events: choosing.events,
        };
        Ok(self.go_on(loader, at_choice, destination, script))
    }

    fn go_on(
        &mut self,
        mut loader: Loader<'_, '_, '_, '_>,
        cursor: Cursor,
        destination: RoomVersion,
        script: &Program<RoomLoading>,
    ) -> Vec<RoomLoadEvent> {
        let after = program::run(cursor, script, &mut loader).after;
        self.stands = after.map_or(LoadStands::Done(destination), |cursor| {
            LoadStands::Loading(ChosenLoad {
                destination,
                cursor,
                actors: loader.actors,
            })
        });
        loader.events
    }
}

struct Cue<'t, 'c> {
    turn: &'t LoadTurn<'c>,
    kind: LoadKind,
    taken: bool,
}

impl<'t, 'c> Cue<'t, 'c> {
    const fn new(turn: &'t LoadTurn<'c>, kind: LoadKind) -> Self {
        Self {
            turn,
            kind,
            taken: false,
        }
    }

    fn wait_for(&mut self, awaited: Awaited) -> Flow {
        if !self.taken && self.turn.answers(awaited, self.kind) {
            self.taken = true;
            Flow::Next
        } else {
            Flow::Stay
        }
    }
}

fn let_go_lines(view: &mut RoomView, events: &mut Vec<RoomLoadEvent>) -> Flow {
    *view = split_ended(*view);
    events.push(RoomLoadEvent::LetGo(Belonging::LineEffects));
    Flow::Next
}

struct ChoiceWalk<'t, 'c> {
    cue: Cue<'t, 'c>,
    view: RoomView,
    events: Vec<RoomLoadEvent>,
    reached_choice: bool,
}

impl Owner<RoomLoading> for ChoiceWalk<'_, '_> {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, step: &RoomLoadStep) -> Flow {
        match *step {
            RoomLoadStep::Await(awaited) => self.cue.wait_for(awaited),
            RoomLoadStep::LetGoLines => let_go_lines(&mut self.view, &mut self.events),
            RoomLoadStep::ChooseVersion => {
                self.reached_choice = true;
                Flow::Stay
            }
            RoomLoadStep::LetGoRest
            | RoomLoadStep::ResetView
            | RoomLoadStep::LayOutCells
            | RoomLoadStep::MapRoom
            | RoomLoadStep::FetchTiles
            | RoomLoadStep::AskMusic
            | RoomLoadStep::SetUp
            | RoomLoadStep::LayColours
            | RoomLoadStep::PlaceActors
            | RoomLoadStep::LaySuitColours => Flow::Stay,
        }
    }
}

struct Loader<'t, 'c, 'r, 'w> {
    cue: Cue<'t, 'c>,
    entering: RoomAndEntrance<'c>,
    resolved: Resolved<'c>,
    room: &'r mut PlayRoom<'w>,
    actors: ActorsPart,
    answer_taken: bool,
    events: Vec<RoomLoadEvent>,
}

impl Owner<RoomLoading> for Loader<'_, '_, '_, '_> {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, step: &RoomLoadStep) -> Flow {
        match *step {
            RoomLoadStep::Await(awaited) => self.cue.wait_for(awaited),
            RoomLoadStep::LetGoLines => let_go_lines(self.room.view, &mut self.events),
            RoomLoadStep::ChooseVersion | RoomLoadStep::AskMusic => Flow::Next,
            RoomLoadStep::PlaceActors => self.place_actors(),
            RoomLoadStep::LetGoRest => self.part(Self::let_go_rest),
            RoomLoadStep::ResetView => self.part(Self::reset_view),
            RoomLoadStep::LayOutCells => self.part(Self::lay_out_cells),
            RoomLoadStep::MapRoom => self.part(Self::map_room),
            RoomLoadStep::FetchTiles => self.part(Self::fetch_tiles),
            RoomLoadStep::SetUp => self.part(Self::set_up),
            RoomLoadStep::LayColours => self.part(Self::lay_colours),
            RoomLoadStep::LaySuitColours => self.part(Self::lay_suit_colours),
        }
    }
}

impl Loader<'_, '_, '_, '_> {
    fn part(&mut self, part: fn(&mut Self)) -> Flow {
        part(self);
        Flow::Next
    }

    fn let_go_rest(&mut self) {
        self.room.blocks.places = Places::default();
        self.events
            .extend(GO_WITH_THE_REST.map(RoomLoadEvent::LetGo));
    }

    const fn reset_view(&mut self) {
        *self.room.view = affine_off(*self.room.view);
    }

    fn lay_out_cells(&mut self) {
        self.room
            .lay_out(self.resolved.built.clone(), self.resolved.version);
        self.events.push(RoomLoadEvent::RoomBuilt);
        if let Some(place) = self.entering.place {
            self.events.push(RoomLoadEvent::StartPlaced {
                her: place.her,
                view: place.view,
            });
        }
    }

    fn map_room(&mut self) {
        self.room.map_room(self.entering.room);
    }

    fn fetch_tiles(&mut self) {
        let colours: Vec<_> = self
            .resolved
            .tileset
            .rows
            .iter()
            .flat_map(|row| row.0)
            .collect();
        let target = &mut self.room.palettes.target;
        target.lay(TILESET_ROWS, ColourInRow::FIRST, &colours);
        let version = self.resolved.version;
        self.events.push(RoomLoadEvent::Uploads {
            tileset: version.tileset,
            patches: version.patches.clone(),
        });
    }

    fn set_up(&mut self) {
        let version = self.resolved.version;
        let room = &mut *self.room;
        room.blocks.lay_placements(&version.placements);
        if let Some((_, doorway)) = self.entering.doorway {
            *room.view = after_door_setup(*room.view, doorway.rule);
        }
        let first_turn = match self.cue.kind {
            LoadKind::Passage(_) if self.cue.turn.passage_runs[Activity::Blocks] => {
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
        if let LoadKind::Passage(doorway) = self.cue.kind {
            self.events.push(RoomLoadEvent::CapBehindHer(doorway));
        }
    }

    fn lay_colours(&mut self) {
        let her = &self.cue.turn.content.her;
        let Palettes { current, target } = &mut *self.room.palettes;
        lay_row(target, sprite_row::<BEAM_COLOURS>(), self.resolved.beam);
        lay_row(current, sprite_row::<BEAM_COLOURS>(), self.resolved.beam);
        lay_row(target, sprite_row::<FLASHING_COLOURS>(), &her.flashing);
        lay_row(target, sprite_row::<COMMON_SPRITES_COLOURS>(), &her.common);
    }

    fn lay_suit_colours(&mut self) {
        let turn = self.cue.turn;
        let suit = turn
            .content
            .her
            .suits
            .worn(&turn.run.inventory.items_switched_on);
        lay_row(
            &mut self.room.palettes.target,
            sprite_row::<SUIT_COLOURS>(),
            suit,
        );
    }

    fn place_actors(&mut self) -> Flow {
        if self.actors.awaiting_answer {
            let answer = self.cue.turn.answer.as_ref().filter(|_| !self.answer_taken);
            let Some(FamiliesAnswer::Reply(reply)) = answer else {
                return Flow::Stay;
            };
            self.answer_taken = true;
            self.take_reply(reply);
        }
        let was = self.actors.reached;
        let now = self.cue.turn.platform_progress;
        self.events
            .extend(now.clearing_since(was).map(RoomLoadEvent::Clearing));
        if !was.has_graphics() && now.has_graphics() {
            self.lay_species_rows();
        }
        self.actors.reached = now.max(was);
        if self.give_increment() || self.actors.reached != RoomLoadProgress::Done {
            Flow::Stay
        } else {
            Flow::Next
        }
    }

    fn take_reply(&mut self, reply: &PopulationReply) {
        let target = &mut self.room.palettes.target;
        for run in &reply.colours {
            target.lay(PaletteRow::Sprite(run.row), run.from, &run.colours);
        }
        self.room.random.number = reply.random;
        self.actors.awaiting_answer = false;
    }

    fn lay_species_rows(&mut self) {
        let target = &mut self.room.palettes.target;
        for &(row, colours) in &self.resolved.species_rows {
            lay_row(target, PaletteRow::Sprite(row), colours);
        }
    }

    fn give_increment(&mut self) -> bool {
        let population = &self.resolved.version.population;
        let up_to = self.actors.reached.placed_of(population.len());
        let from = self.actors.given;
        let Some(entries) = population
            .get(from..up_to)
            .filter(|given| !given.is_empty())
        else {
            return false;
        };
        self.events.push(RoomLoadEvent::Population(Population {
            first: ActorSlot(from),
            entries: entries.to_vec(),
            station: self.cue.turn.station(),
            random: self.room.random.number,
        }));
        self.actors.given = up_to;
        self.actors.awaiting_answer = true;
        true
    }
}

fn lay_row(palette: &mut Palette, row: PaletteRow, colours: &RowColours) {
    palette.lay(row, ColourInRow::FIRST, &colours.0);
}
