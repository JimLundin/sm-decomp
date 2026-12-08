use actors::ceres::StationProgress;
use actors::{ActorSlot, Clearing, Population, PopulationEntry, PopulationReply};
use camera::ViewPosition;
use enum_map::Enum;
use render::{BackgroundRow, ColourInRow, PaletteRow, Palettes, RowColours, SpriteRow};
use serde::Deserialize;
use session::progress::{Condition, EnteredRoom, Progress, RoomStates};
use shared_random::RandomNumber;
use tilemap::{PackedSlopes, Places, ScreensAtStart};
use types::program::{self, Flow, Frames, Owner, Program, Step};
use types::{Area, DoorwayId, Pair, Position, Set};

use crate::doors::{Activity, DoorCell, RoomCall};
use crate::landing_load::LoadPhase;
use crate::loader::aim::{Aim, Resolved, aim, resolve};
use crate::loader::content::{LoaderContent, TilePatchId, TilesetId, VersionScreens, VersionSetup};
use crate::loader::request::{RoomLoadProgress, RoomLoadRefusal};
use crate::loader::script::{Awaited, RoomLoadStep, RoomLoading, script};
use crate::loader::state::{ActorsPart, Destination, LoadKind, RoomLoadState};
use crate::shaft_entry::door::{FirstBlockScriptTurn, RoomSetup, start_room_setup};
use crate::shaft_entry::state::RoomView;
use crate::shaft_entry::view::{affine_off, after_door_setup, split_ended};

#[derive(Clone, Debug)]
pub struct PlayRoom {
    pub blocks: tilemap::State,
    pub blocks_content: tilemap::RoomContent,
    pub slopes: PackedSlopes,
    pub door_cells: Vec<DoorCell>,
    pub palettes: Palettes,
    pub view: RoomView,
    pub camera: camera::Room,
    pub map: hud::Room,
    pub area: Area,
    pub random: RandomNumber,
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
    pub station: StationProgress,
    pub platform: RoomLoadProgress,
    pub passage_runs: Set<Activity>,
    pub reply: Option<PopulationReply>,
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
const FLASHING_SPRITE_ROW: u16 = 0;
const SUIT_SPRITE_ROW: u16 = 4;
const COMMON_SPRITE_ROW: u16 = 5;
const BEAM_SPRITE_ROW: u16 = 6;

const FLASHING_ROW: PaletteRow = PaletteRow::Sprite(SpriteRow::of::<FLASHING_SPRITE_ROW>());
const SUIT_ROW: PaletteRow = PaletteRow::Sprite(SpriteRow::of::<SUIT_SPRITE_ROW>());
const COMMON_ROW: PaletteRow = PaletteRow::Sprite(SpriteRow::of::<COMMON_SPRITE_ROW>());
const BEAM_ROW: PaletteRow = PaletteRow::Sprite(SpriteRow::of::<BEAM_SPRITE_ROW>());
const TILESET_ROWS: PaletteRow = PaletteRow::Background(BackgroundRow::FIRST);

impl LoadTurn<'_> {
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

    fn names_other_doorway(&self, awaited: Option<Awaited>, kind: LoadKind) -> bool {
        matches!(
            (awaited, self.cue),
            (
                Some(Awaited::BuildRoom),
                LoadCue::Call(RoomCall::BuildRoom(_))
            )
        ) && !self.answers(Awaited::BuildRoom, kind)
    }
}

fn awaited_at(script: &Program<RoomLoading>, state: &RoomLoadState) -> Option<Awaited> {
    let program::At::Before(step) = state.cursor?.at else {
        return None;
    };
    let Step::Family(RoomLoadStep::Await(awaited)) = script.0.get(step.0)? else {
        return None;
    };
    Some(*awaited)
}

impl RoomLoadState {
    pub fn turn(
        &mut self,
        room: &mut PlayRoom,
        turn: &LoadTurn<'_>,
    ) -> Result<Vec<RoomLoadEvent>, RoomLoadRefusal> {
        let Some(cursor) = self.cursor else {
            return Ok(Vec::new());
        };
        let script = script(self.kind);
        let other = turn.names_other_doorway(awaited_at(&script, self), self.kind);
        let aim = aim(self.kind, turn.content, other)?;
        let resolved = self
            .destination
            .map(|destination| resolve(&aim, destination.version, turn.content, turn.run))
            .transpose()?;
        let mut work = Work {
            kind: self.kind,
            destination: self.destination,
            actors: self.actors,
            room: room.clone(),
            turn,
            aim,
            resolved,
            cue_taken: false,
            reply_taken: false,
            events: Vec::new(),
            refusal: None,
        };
        let after = program::run(cursor, &script, &mut work).after;
        if let Some(refusal) = work.refusal {
            return Err(refusal);
        }
        *self = Self {
            kind: self.kind,
            destination: work.destination,
            cursor: after,
            actors: work.actors,
        };
        *room = work.room;
        Ok(work.events)
    }
}

struct Work<'t, 'c> {
    kind: LoadKind,
    destination: Option<Destination>,
    actors: ActorsPart,
    room: PlayRoom,
    turn: &'t LoadTurn<'c>,
    aim: Aim<'c>,
    resolved: Option<Resolved<'c>>,
    cue_taken: bool,
    reply_taken: bool,
    events: Vec<RoomLoadEvent>,
    refusal: Option<RoomLoadRefusal>,
}

impl Owner<RoomLoading> for Work<'_, '_> {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, step: &RoomLoadStep) -> Flow {
        match *step {
            RoomLoadStep::Await(awaited) => self.wait_for(awaited),
            RoomLoadStep::ChooseVersion => self.choose_version(),
            RoomLoadStep::PlaceActors => self.place_actors(),
            RoomLoadStep::LetGoLines => self.part(Self::let_go_lines),
            RoomLoadStep::LetGoRest => self.part(Self::let_go_rest),
            RoomLoadStep::ResetView => self.part(Self::reset_view),
            RoomLoadStep::LayOutCells => self.part(Self::lay_out_cells),
            RoomLoadStep::MapRoom => self.part(Self::map_room),
            RoomLoadStep::FetchTiles => self.part(Self::fetch_tiles),
            RoomLoadStep::AskMusic => Flow::Next,
            RoomLoadStep::SetUp => self.part(Self::set_up),
            RoomLoadStep::LayColours => self.part(Self::lay_colours),
            RoomLoadStep::LaySuitColours => self.part(Self::lay_suit_colours),
        }
    }
}

impl Work<'_, '_> {
    fn part(&mut self, part: fn(&mut Self)) -> Flow {
        part(self);
        Flow::Next
    }

    fn wait_for(&mut self, awaited: Awaited) -> Flow {
        if !self.cue_taken && self.turn.answers(awaited, self.kind) {
            self.cue_taken = true;
            Flow::Next
        } else {
            Flow::Stay
        }
    }

    fn let_go(&mut self, belonging: Belonging) {
        self.events.push(RoomLoadEvent::LetGo(belonging));
    }

    fn let_go_lines(&mut self) {
        self.room.view = split_ended(self.room.view);
        self.let_go(Belonging::LineEffects);
    }

    fn let_go_rest(&mut self) {
        self.room.blocks.places = Places::default();
        for belonging in GO_WITH_THE_REST {
            self.let_go(belonging);
        }
    }

    fn choose_version(&mut self) -> Flow {
        let aim = self.aim;
        let conditions: Vec<Condition> = aim
            .room
            .versions
            .iter()
            .map(|version| version.condition)
            .collect();
        let entered = EnteredRoom {
            area: aim.room.area,
            entered_by: aim.doorway.map(|(doorway, _)| doorway),
        };
        let states = RoomStates {
            conditional: &conditions,
        };
        let version = states.choose(self.turn.run, entered);
        match resolve(&aim, version, self.turn.content, self.turn.run) {
            Ok(resolved) => {
                self.resolved = Some(resolved);
                self.destination = Some(Destination {
                    room: aim.room_id,
                    version,
                });
                Flow::Next
            }
            Err(refusal) => {
                self.refusal = Some(refusal);
                Flow::Stay
            }
        }
    }

    const fn reset_view(&mut self) {
        self.room.view = affine_off(self.room.view);
    }

    fn lay_out_cells(&mut self) {
        let Some(resolved) = self.resolved else {
            return;
        };
        let content = self.turn.content;
        let version = resolved.version;
        let room = &mut self.room;
        let mut cells = version.cells.clone();
        content
            .slope_shapes
            .place_packed(&mut cells, &version.slopes)
            .unwrap_or_default();
        room.blocks.cells = cells;
        room.slopes = version.slopes.clone();
        room.blocks
            .start_screens(&at_start(&version.screens, resolved));
        room.blocks_content = version.blocks.clone();
        let dark_beyond = |exit| {
            content
                .doorways
                .get(&exit)
                .map(|doorway| doorway.items_dark)
                .ok_or(exit)
        };
        room.door_cells = DoorCell::of_room(&room.blocks.cells, &room.blocks_content, dark_beyond)
            .unwrap_or_default();
        let size = Pair {
            x: usize::from(resolved.size.across()),
            y: usize::from(resolved.size.down()),
        };
        let screens = room.blocks.screens.kinds.to_vec();
        if let Ok(camera) = camera::Room::new(screens, size, self.aim.room.heights) {
            room.camera = camera;
        }
        self.events.push(RoomLoadEvent::RoomBuilt);
        if let Some(place) = self.aim.place {
            self.events.push(RoomLoadEvent::StartPlaced {
                her: place.her,
                view: place.view,
            });
        }
    }

    fn map_room(&mut self) {
        let plan = self.aim.room;
        self.room.map = hud::Room {
            cell: Pair {
                x: plan.map_place.x,
                y: plan.map_place.y.saturating_add(HUD_MAP_ROW_SHIFT),
            },
            blocks: Pair {
                x: u16::from(plan.size.x).saturating_mul(BLOCKS_PER_SCREEN),
                y: u16::from(plan.size.y).saturating_mul(BLOCKS_PER_SCREEN),
            },
        };
        self.room.area = plan.area;
    }

    fn fetch_tiles(&mut self) {
        let Some(resolved) = self.resolved else {
            return;
        };
        let colours: Vec<_> = resolved.tileset.rows.iter().flat_map(|row| row.0).collect();
        let target = &mut self.room.palettes.target;
        target.lay(TILESET_ROWS, ColourInRow::FIRST, &colours);
        self.events.push(RoomLoadEvent::Uploads {
            tileset: resolved.version.tileset,
            patches: resolved.version.patches.clone(),
        });
    }

    fn set_up(&mut self) {
        let Some(resolved) = self.resolved else {
            return;
        };
        let version = resolved.version;
        let room = &mut self.room;
        room.blocks
            .start_placements(&version.placements)
            .unwrap_or_default();
        if let Some((_, doorway)) = self.aim.doorway {
            room.view = after_door_setup(room.view, doorway.rule);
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
        if let Some(setup) = setup {
            self.events.push(RoomLoadEvent::SetUp(setup));
        }
        if let LoadKind::Passage(doorway) = self.kind {
            self.events.push(RoomLoadEvent::CapBehindHer(doorway));
        }
    }

    fn lay_colours(&mut self) {
        let Some(resolved) = self.resolved else {
            return;
        };
        let her = &self.turn.content.her;
        let Palettes { current, target } = &mut self.room.palettes;
        lay_row(target, BEAM_ROW, resolved.beam);
        lay_row(current, BEAM_ROW, resolved.beam);
        lay_row(target, FLASHING_ROW, &her.flashing);
        lay_row(target, COMMON_ROW, &her.common);
    }

    fn lay_suit_colours(&mut self) {
        let switched_on = &self.turn.run.inventory.items_switched_on;
        let suit = self.turn.content.her.suits.worn(switched_on);
        lay_row(&mut self.room.palettes.target, SUIT_ROW, suit);
    }

    fn place_actors(&mut self) -> Flow {
        if self.actors.awaiting_reply {
            let Some(reply) = self.turn.reply.as_ref().filter(|_| !self.reply_taken) else {
                return Flow::Stay;
            };
            self.reply_taken = true;
            self.take_reply(reply);
        }
        let was = self.actors.reached;
        let now = self.turn.platform;
        if let Some(clearing) = now.clearing_since(was) {
            self.events.push(RoomLoadEvent::Clearing(clearing));
        }
        if !was.has_graphics() && now.has_graphics() {
            self.lay_species_rows();
        }
        self.actors.reached = now.furthest(was);
        if self.give_increment() {
            return Flow::Stay;
        }
        if self.actors.reached == RoomLoadProgress::Done {
            Flow::Next
        } else {
            Flow::Stay
        }
    }

    fn take_reply(&mut self, reply: &PopulationReply) {
        let target = &mut self.room.palettes.target;
        for run in &reply.colours {
            target.lay(PaletteRow::Sprite(run.row), run.from, &run.colours);
        }
        self.room.random = reply.random;
        self.actors.awaiting_reply = false;
    }

    fn lay_species_rows(&mut self) {
        let Some(resolved) = self.resolved else {
            return;
        };
        for listed in &resolved.version.species {
            if let Some(colours) = self.turn.content.species.get(&listed.species) {
                let target = &mut self.room.palettes.target;
                lay_row(target, PaletteRow::Sprite(listed.row), colours);
            }
        }
    }

    fn give_increment(&mut self) -> bool {
        let Some(resolved) = self.resolved else {
            return false;
        };
        let population = &resolved.version.population;
        let up_to = self.actors.reached.placed_of(population.len());
        let from = self.actors.given;
        let Some(residents) = population
            .get(from..up_to)
            .filter(|given| !given.is_empty())
        else {
            return false;
        };
        let entries = residents
            .iter()
            .zip(from..)
            .map(|(resident, slot)| PopulationEntry {
                slot: ActorSlot(slot),
                family: resident.family,
                place: resident.place,
            })
            .collect();
        self.events.push(RoomLoadEvent::Population(Population {
            entries,
            station: self.turn.station,
            random: self.room.random,
        }));
        self.actors.given = up_to;
        self.actors.awaiting_reply = true;
        true
    }
}

fn lay_row(palette: &mut render::Palette, row: PaletteRow, colours: &RowColours) {
    palette.lay(row, ColourInRow::FIRST, &colours.0);
}

fn at_start(screens: &VersionScreens, resolved: Resolved<'_>) -> ScreensAtStart {
    let size = resolved.size;
    match screens {
        VersionScreens::Table(kinds) => ScreensAtStart::Table {
            size,
            kinds: *kinds,
        },
        VersionScreens::Own(own) => ScreensAtStart::Preset {
            size,
            own: own.clone(),
        },
    }
}
