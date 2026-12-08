use super::{Content, Fault, Rules};
use crate::production::room_loading::{self, LoadFault};
use crate::production::shaft_entry;
use actors::ceres::{CeresPlacing, PlacedActor, StationActors};
use actors::{FamiliesAnswer, answer_population};
use player::PlayerReport;
use render::Palettes;
use rooms::doors::{Arrival, Doors, Exports, FrameOfPlay, Scene};
use rooms::loader::{
    LoadCue, LoadKind, LoadReady, LoadTurn, PlayRoom, RoomLoadEvent, RoomLoadState,
};
use rooms::shaft_entry::door::RoomSetup;
use types::{Pair, Parts};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub id: data::id::RoomId,
    pub area: types::Area,
    pub entered_through: Option<types::DoorwayId>,
    pub tileset: Option<data::id::TilesetId>,
    pub entry: shaft_entry::State,
    pub blocks: tilemap::State,
    pub content: tilemap::RoomContent,
    pub enemies: Vec<types::Hitbox>,
    pub camera: camera::Room,
}

pub struct RoomCheckpoint(Vec<u8>);

impl Room {
    /// The room a start loads over: one cell and the screens carried from before, which the
    /// load lays out afresh.
    #[must_use]
    pub fn before_start(kinds: [types::ScreenKind; tilemap::SCREEN_COUNT]) -> Option<Self> {
        let cell = types::room_cell::RoomCell {
            kind: types::room_cell::CellKind::Air,
            mark: types::room_cell::Mark::Number(0),
            look: types::Look::default(),
        };
        Some(Self {
            id: data::id::RoomId(0),
            area: types::Area::Ceres,
            entered_through: None,
            tileset: None,
            entry: shaft_entry::State::default(),
            blocks: tilemap::State {
                cells: tilemap::RoomCells::new(1, vec![cell])?,
                places: tilemap::Places::default(),
                screens: tilemap::Screens {
                    size: tilemap::ScreensSize::new(1, 1)?,
                    kinds,
                },
            },
            content: crate::content::loader::exits([]),
            enemies: Vec::new(),
            camera: camera::Room::new(
                vec![types::ScreenKind::Closed],
                Pair { x: 1, y: 1 },
                camera::Heights {
                    while_not_rising: core::num::Wrapping(0),
                    while_rising: core::num::Wrapping(0),
                },
            )
            .ok()?,
        })
    }

    #[must_use]
    pub fn checkpoint(&self) -> RoomCheckpoint {
        RoomCheckpoint(canonical::to_bytes(self))
    }

    pub fn restore(&mut self, checkpoint: &RoomCheckpoint) -> Result<(), canonical::DecodeError> {
        *self = canonical::from_bytes(&checkpoint.0)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passing {
    pub work_begun: bool,
    pub work_done: bool,
    pub publishes: bool,
    pub enemy_tiles: EnemyTileTransfer,
    pub shaft_background: super::room_tiles::ShaftBackground,
    pub shaft_raster: ShaftRaster,
    pub room_hdma: RoomHdma,
    pub audio: PassageAudio,
    pub random: Option<shared_random::RandomSequence>,
    pub start: super::arrival::Readiness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyTileTransfer {
    Waiting,
    Published,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftRaster {
    Pending,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomHdma {
    Hold,
    Reset,
    RidleyMainScreenComplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageAudio {
    pub shaft_reply: Option<sound::audio::Request>,
    pub sounds_sent: bool,
    pub music_ready: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub doors: Doors,
    /// The room load the held doorway's passage drives.
    pub load: Option<RoomLoadState>,
    pub room: Room,
    pub station: types::StationId,
    pub map_room: hud::Room,
}

pub struct PassageCheckpoint {
    room: RoomCheckpoint,
    doors: Doors,
    load: Option<RoomLoadState>,
    station: types::StationId,
    map_room: hud::Room,
    samus: player::State,
    camera: camera::Camera,
    palette: Palettes,
}

impl super::State {
    #[must_use]
    pub fn passage_checkpoint(&self) -> PassageCheckpoint {
        let passage = &self.passage;
        PassageCheckpoint {
            room: passage.room.checkpoint(),
            doors: passage.doors,
            load: passage.load,
            station: passage.station,
            map_room: passage.map_room,
            samus: self.samus.clone(),
            camera: self.camera,
            palette: self.palette.clone(),
        }
    }

    pub fn restore_passage(
        &mut self,
        checkpoint: &PassageCheckpoint,
    ) -> Result<(), canonical::DecodeError> {
        self.passage.room.restore(&checkpoint.room)?;
        self.passage.doors = checkpoint.doors;
        self.passage.load = checkpoint.load;
        self.passage.station = checkpoint.station;
        self.passage.map_room = checkpoint.map_room;
        self.samus = checkpoint.samus.clone();
        self.camera = checkpoint.camera;
        self.palette.clone_from(&checkpoint.palette);
        Ok(())
    }
}

impl State {
    #[must_use]
    pub const fn held(&self) -> Option<types::DoorwayId> {
        self.doors.doorway()
    }

    pub(super) fn in_play(
        &self,
        her: &PlayerReport,
        countdown_begun: bool,
        scene: &Scene,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<Exports, Fault> {
        let world = &content.rooms.world;
        let door_cells = room_loading::door_cells(
            world,
            self.room.id,
            &self.room.blocks.cells,
            &self.room.content,
        )
        .map_err(Fault::Load)?;
        let play = FrameOfPlay {
            reached: her
                .outcome
                .as_ref()
                .map_or(&[], |outcome| outcome.reached.as_slice()),
            door_cells: &door_cells,
            here_dark: room_loading::items_dark(world, self.room.id).map_err(Fault::Load)?,
        };
        let exports = self.doors.step(
            scene.clone(),
            &doors_inputs(play, countdown_begun, None, passing, content),
            &rules.doors,
        );
        if let Some(through) = exports.doors.doorway()
            && room_loading::area_entered(world, through).map_err(Fault::Load)? != self.room.area
        {
            return Err(Fault::NewArea);
        }
        Ok(exports)
    }

    pub(super) fn passed(&mut self, doors: Doors, loaded: &mut Loaded) {
        if let Some(room) = loaded.room.take() {
            self.room = room;
        }
        self.map_room = loaded.map_room;
        self.doors = doors;
        self.load = loaded.load.filter(|_| self.doors != Doors::Play);
    }
}

impl super::State {
    fn publish_tileset(
        &mut self,
        tileset: data::id::TilesetId,
        content: &Content,
    ) -> Result<(), Fault> {
        let sheet = content
            .rooms
            .tilesets
            .get(tileset)
            .map(|tileset| &tileset.sheet)
            .ok_or(Fault::Load(LoadFault::Tileset))?;
        self.room_video
            .tileset(sheet)
            .ok_or(Fault::Load(LoadFault::Tileset))?;
        Ok(())
    }

    pub(super) fn load_passage_contents(
        &mut self,
        report: &rooms::doors::Report,
        passing: &Passing,
        content: &Content,
        palette: &mut Palettes,
        random: &mut shared_random::RandomSequence,
    ) -> Result<Loaded, Fault> {
        let loaded = self.load_with_overlay(report, content, palette, random)?;
        let destination = loaded.room.as_ref().unwrap_or(&self.passage.room);
        let graphics = content.graphics.as_deref();
        match passing.room_hdma {
            RoomHdma::Reset => self.room_video.reset_ridley_main_screen(),
            RoomHdma::RidleyMainScreenComplete
                if destination.id == data::assets::world::rooms::CERES_RIDLEY_ROOM =>
            {
                self.room_video.finish_ridley_main_screen(
                    graphics.ok_or(Fault::RidleyMainScreen)?.ridley_main_screen,
                );
            }
            RoomHdma::Hold | RoomHdma::RidleyMainScreenComplete => {}
        }
        let raster = (passing.shaft_raster == ShaftRaster::Finished
            && destination.entry.haze == shaft_entry::Haze::Red
            && destination.entry.view.room.split != rooms::shaft_entry::state::ViewSplit::Unsplit)
            .then(|| {
                graphics
                    .map(|graphics| &graphics.shaft_raster)
                    .ok_or(Fault::ShaftRaster)
            })
            .transpose()?;
        if let Some(tileset) = loaded.taken.uploads {
            self.publish_tileset(tileset, content)?;
        } else {
            self.finish_shaft_background(
                loaded.room.as_ref(),
                passing.shaft_background,
                graphics.map_or(&[], |graphics| graphics.shaft_effects.as_slice()),
            )?;
        }
        if passing.enemy_tiles == EnemyTileTransfer::Published
            && let Some(destination) = loaded.load.and_then(|load| load.ready.destination())
        {
            let tiles = &room_loading::version(&content.rooms.world, destination)
                .ok_or(Fault::Load(LoadFault::Tileset))?
                .door_enemy_tiles;
            self.room_video
                .install_door_enemy_tiles(tiles)
                .ok_or(Fault::DoorEnemyGraphics)?;
        }
        if let Some(raster) = raster {
            self.room_video.finish_shaft_hdma(raster);
        }
        Ok(loaded)
    }

    pub(super) fn finish_shaft_background(
        &mut self,
        room: Option<&Room>,
        work: super::room_tiles::ShaftBackground,
        effects: &[u16],
    ) -> Result<(), Fault> {
        if room.unwrap_or(&self.passage.room).entry.view.affine() {
            let mut background = self.room_tiles;
            background.advance(work);
            if background != self.room_tiles {
                background
                    .install_background(&mut self.room_video.video, effects)
                    .ok_or(Fault::Load(LoadFault::Tileset))?;
                self.room_tiles = background;
            }
        }
        Ok(())
    }

    pub(super) fn finish_passage(&mut self, exports: &Exports, loaded: &mut Loaded) {
        self.passage.passed(exports.doors, loaded);
        if exports.report.runs[rooms::doors::Activity::Blocks] {
            self.passage.room.entry.run_blocks();
        }
    }

    pub(super) fn load_with_overlay(
        &mut self,
        report: &rooms::doors::Report,
        content: &Content,
        palette: &mut Palettes,
        random: &mut shared_random::RandomSequence,
    ) -> Result<Loaded, Fault> {
        let loaded = self.load(report, content, palette, random)?;
        if loaded.taken.shaft_placement.is_some() {
            let art = &content.graphics.as_deref().ok_or(Fault::Escape)?.shaft;
            super::room_video::ShaftOverlay::publish(&mut self.room_video.video, art)
                .ok_or(Fault::Escape)?;
        }
        Ok(loaded)
    }

    /// One turn of the held doorway's room load on the passage's call, and, when it gives the
    /// population, the families' answer on a second turn of the same frame.
    pub(super) fn load(
        &self,
        report: &rooms::doors::Report,
        content: &Content,
        palette: &mut Palettes,
        random: &mut shared_random::RandomSequence,
    ) -> Result<Loaded, Fault> {
        let Some(through) = self.passage.held() else {
            return Ok(Loaded {
                load: self.passage.load,
                room: None,
                map_room: self.passage.map_room,
                taken: Taken::default(),
            });
        };
        let kind = LoadKind::Passage(through);
        let mut turns = Turns {
            load: self
                .passage
                .load
                .filter(|load| load.kind == kind)
                .unwrap_or_else(|| RoomLoadState::new(kind)),
            room: self.passage.room.clone(),
            map: self.passage.map_room,
            palette,
            random,
        };
        let turn = LoadTurn {
            cue: report.call.map_or(LoadCue::Frame, LoadCue::Call),
            content: &content.loader,
            owner_sets: &content.owner_sets,
            run: &self.progress,
            stage: self.station.stage,
            passage_runs: report.runs,
            answer: None,
        };
        let taken = turns.run(
            &turn,
            Some(through),
            &content.ceres_colours,
            |room, sealing, ready| {
                if let Some(setup) = self.setup(through, ready, content)? {
                    room.entry.fetched(setup, sealing).map_err(Fault::Load)?;
                    super::room_video::show_affine(&mut room.entry);
                }
                Ok(())
            },
        )?;
        Ok(Loaded {
            load: Some(turns.load),
            room: Some(turns.room),
            map_room: turns.map,
            taken,
        })
    }

    fn setup(
        &self,
        through: types::DoorwayId,
        ready: LoadReady,
        content: &Content,
    ) -> Result<Option<shaft_entry::Setup>, Fault> {
        let Some(destination) = ready.destination() else {
            return Ok(None);
        };
        let unknown = || Fault::Load(LoadFault::Room(through));
        let version =
            room_loading::version(&content.rooms.world, destination).ok_or_else(unknown)?;
        let door = content
            .loader
            .doorways
            .get(&through)
            .ok_or_else(unknown)?
            .rule;
        Ok(Some(shaft_entry::Setup {
            door,
            room: version.setup,
            ridley_beaten: self.progress.defeated[types::Area::Ceres][types::BossKind::MainBoss],
        }))
    }
}

/// A room load's State and what its turns lay over.
pub(super) struct Turns<'p> {
    pub(super) load: RoomLoadState,
    pub(super) room: Room,
    pub(super) map: hud::Room,
    pub(super) palette: &'p mut Palettes,
    pub(super) random: &'p mut shared_random::RandomSequence,
}

impl Turns<'_> {
    /// One turn of the load and, when it gives the population, the families' answer on a second
    /// turn, after `set_up` finishes what the contents' setup leaves to game.
    pub(super) fn run(
        &mut self,
        turn: &LoadTurn<'_>,
        entered: Option<types::DoorwayId>,
        ceres_colours: &actors::ceres::PopulationColourSets,
        set_up: impl FnOnce(&mut Room, Option<RoomSetup>, LoadReady) -> Result<(), Fault>,
    ) -> Result<Taken, Fault> {
        let events = self.turn(turn)?;
        let mut taken = Taken::default();
        let population = taken.take(&events, &mut self.room, entered, self.load.ready);
        if let Some(population) = population {
            set_up(&mut self.room, taken.setup, self.load.ready)?;
            let mut held = StationActors::empty();
            let placing = answer_population(&population, &mut held, ceres_colours);
            self.turn(&LoadTurn {
                cue: LoadCue::Frame,
                answer: Some(placing.answer.clone()),
                ..turn.clone()
            })?;
            taken.placing(placing, held, &population, &self.room.entry.view)?;
        }
        Ok(taken)
    }

    fn turn(&mut self, turn: &LoadTurn<'_>) -> Result<Vec<RoomLoadEvent>, Fault> {
        let room = &mut self.room;
        let mut door_cells = Vec::new();
        let mut play = PlayRoom {
            blocks: &mut room.blocks,
            blocks_content: &mut room.content,
            packed_slopes: &mut room.entry.packed_slopes,
            door_cells: &mut door_cells,
            view: &mut room.entry.view.room,
            camera: &mut room.camera,
            map: &mut self.map,
            area: &mut room.area,
            palettes: self.palette,
            random: self.random,
        };
        self.load.turn(&mut play, turn).map_err(Fault::RoomLoad)
    }
}

/// What game takes from a turn's events: the encoders' uploads, the setup's door and the
/// families' answer to the population.
#[derive(Default)]
pub(super) struct Taken {
    pub(super) uploads: Option<data::id::TilesetId>,
    setup: Option<RoomSetup>,
    pub(super) placed: Option<Placed>,
    pub(super) shaft_placement: Option<actors::ceres::OverlayPlacement>,
}

impl Taken {
    /// Takes the events and gives the population the families answer. The old room's actors
    /// go whole as the answer's arrive (`Clearing::Whole` comes with every population).
    fn take(
        &mut self,
        events: &[RoomLoadEvent],
        room: &mut Room,
        entered: Option<types::DoorwayId>,
        ready: LoadReady,
    ) -> Option<actors::Population> {
        let mut population = None;
        for event in events {
            match event {
                RoomLoadEvent::RoomBuilt => {
                    if let Some(destination) = ready.destination() {
                        room.id = data::id::RoomId(destination.room.0);
                    }
                    room.entered_through = entered;
                    room.enemies = Vec::new();
                    room.entry.placement = rooms::shaft_entry::state::DoorPlacement::Absent;
                    room.entry.haze = shaft_entry::Haze::Absent;
                }
                RoomLoadEvent::Uploads { tileset, .. } => {
                    let id = data::id::TilesetId(tileset.0);
                    room.tileset = Some(id);
                    self.uploads = Some(id);
                }
                RoomLoadEvent::SetUp(setup) => self.setup = Some(*setup),
                RoomLoadEvent::Population(given) => population = Some(given.clone()),
                RoomLoadEvent::Clearing(_)
                | RoomLoadEvent::LetGo(_)
                | RoomLoadEvent::StartPlaced { .. }
                | RoomLoadEvent::CapBehindHer(_) => {}
            }
        }
        population
    }
}

pub(super) fn draws_jump(doors: Doors, passing: &Passing, report: &rooms::doors::Report) -> bool {
    if doors.brightening() {
        passing.work_begun
    } else {
        report.runs[rooms::doors::Activity::Drawn]
    }
}

pub(super) struct Loaded {
    pub(super) load: Option<RoomLoadState>,
    pub(super) room: Option<Room>,
    pub(super) map_room: hud::Room,
    pub(super) taken: Taken,
}

/// The families' answer, as the station takes it.
pub(super) struct Placed {
    pub(super) actors: StationActors,
    pub(super) station: actors::ceres::StationProgress,
    pub(super) vents: Vec<actors::ceres::Vent>,
    pub(super) ridley: Option<actors::ceres::RidleyPlacing>,
    pub(super) shaft: Option<super::shaft::EscapeShaft>,
}

impl Taken {
    fn placing(
        &mut self,
        placing: CeresPlacing,
        actors: StationActors,
        population: &actors::Population,
        view: &shaft_entry::View,
    ) -> Result<(), Fault> {
        if placing.answer == FamiliesAnswer::Unsupported {
            return Err(Fault::StationActor);
        }
        let mut placed = Placed {
            actors,
            station: placing.station,
            vents: Vec::new(),
            ridley: None,
            shaft: None,
        };
        let mut overlay = None;
        let mut mounted = Vec::new();
        for actor in placing.placed {
            match actor {
                PlacedActor::Vent(vent) => placed.vents.push(vent),
                PlacedActor::MountedVent(vent) => mounted.push(vent),
                PlacedActor::Overlay(placement) => overlay = Some(placement),
                PlacedActor::Ridley(ridley) => placed.ridley = Some(*ridley),
                PlacedActor::Door(_) => {}
            }
        }
        if let Some(placement) = overlay {
            placed.shaft = Some(super::shaft::EscapeShaft::place(
                view,
                placement.overlay,
                mounted,
                &mounted_slots(population),
            )?);
            self.shaft_placement = Some(placement);
        }
        self.placed = Some(placed);
        Ok(())
    }
}

/// The places in the population the mounted vents take, which the shaft's picture draws them
/// by: the population gives its entries in the order of the cartridge's slots.
fn mounted_slots(population: &actors::Population) -> Vec<usize> {
    use actors::ceres::{CeresEntry, VentMount};
    (0..)
        .zip(&population.entries)
        .filter(|(_, entry)| {
            matches!(
                entry.family,
                actors::ActorFamily::Ceres(CeresEntry::Vent(
                    VentMount::ShaftLeft | VentMount::ShaftRight
                ))
            )
        })
        .map(|(slot, _)| slot)
        .collect()
}

pub(super) const fn enemies_run_before_fade(doors: Doors, passing: &Passing) -> bool {
    passing.work_done && doors.brightening()
}

pub(super) fn scene(
    samus: &player::movement::Samus,
    camera: &camera::Camera,
    palette: &Palettes,
) -> Scene {
    Scene {
        her: samus.position,
        seen: Pair {
            x: camera.seen().x.pixel(),
            y: camera.seen().y.pixel(),
        },
        camera: camera.position(),
        palettes: palette.clone(),
    }
}

pub(super) const fn doors_inputs<'a>(
    play: FrameOfPlay<'a>,
    countdown_begun: bool,
    doorway: Option<Arrival>,
    passing: &Passing,
    content: &Content,
) -> rooms::doors::Inputs<'a> {
    rooms::doors::Inputs {
        play,
        turn_ready: passing.work_done,
        publishes: passing.publishes,
        sounds_sent: passing.audio.sounds_sent,
        music_ready: passing.audio.music_ready,
        timer_running: countdown_begun,
        doorway,
        groups: content.colour_groups,
    }
}

pub(super) const OUT_OF_PLAY: FrameOfPlay<'static> = FrameOfPlay {
    reached: &[],
    door_cells: &[],
    here_dark: false,
};
