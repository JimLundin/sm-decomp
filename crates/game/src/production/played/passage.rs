use super::{Content, Fault, Rules};
use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::ActorFault;
use crate::production::room_loading::{self, LoadFault};
use crate::production::shaft_entry;
use actors::population::placing::PlacedActor;
use actors::population::roster::StationActors;
use actors::population::stage::Stage;
use actors::{PopulationPlacement, answer_population};
use player::PlayerReport;
use render::Palettes;
use rooms::doors::{
    Doors, Exports, FrameOfPlay, PassagePublication, PassageSounds, PassageTimer, PassageWork,
    RoomMusic, Scene,
};
use rooms::loader::{LoadTurn, RoomId, RoomLoad, TilesetId};
use session::progress::Progress;
use types::{Pair, Parts};

pub const NO_MUSIC_NAMED: RoomMusic = RoomMusic {
    set: None,
    track: None,
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub id: RoomId,
    pub area: types::Area,
    pub entered_through: Option<types::DoorwayId>,
    pub tileset: Option<TilesetId>,
    pub entry: shaft_entry::State,
    pub blocks: tilemap::State,
    pub content: tilemap::RoomContent,
    pub enemies: Vec<types::Hitbox>,
    pub camera: camera::Room,
    pub music: RoomMusic,
}

pub struct RoomCheckpoint(Vec<u8>);

impl Room {
    pub fn checkpoint(&self) -> Result<RoomCheckpoint, canonical::EncodeError> {
        canonical::try_to_bytes(self).map(RoomCheckpoint)
    }

    pub fn restore(&mut self, checkpoint: &RoomCheckpoint) -> Result<(), canonical::DecodeError> {
        *self = canonical::from_bytes(&checkpoint.0)?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passing {
    pub timing: Timing,
    pub admitted: Admitted,
}

pub(super) struct ExportTurn<'a> {
    pub(super) state: &'a super::State,
    pub(super) passing: &'a Passing,
    pub(super) content: &'a Content,
    pub(super) rules: &'a Rules,
}

impl play::DoorExport for ExportTurn<'_> {
    type Inputs = super::station::OwnerInputs;
    type Candidate = Exports;
    type Refusal = Fault;

    fn export(
        self,
        doors: &Doors,
        fade: PassageWork,
        inputs: &mut Self::Inputs,
    ) -> Result<Exports, Fault> {
        let state = self.state;
        let content = self.content;
        let arrival = doors
            .doorway()
            .map(|through| room_loading::arrival(&content.rooms.world, through))
            .transpose()
            .map_err(Fault::Load)?;
        let candidate = doors.clone().step(
            scene(&state.samus.movement, &state.camera, &inputs.palette),
            &rooms::doors::Inputs {
                turn_ready: fade,
                doorway: arrival,
                escape: state.escape_picture_context(),
                ..self.passing.doors_inputs(
                    OUT_OF_PLAY,
                    super::hud::countdown_begun(&state.hud),
                    (&state.passage.room.music, content),
                )
            },
            &self.rules.doors,
        );
        inputs.palette = candidate.scene.palettes.clone();
        Ok(candidate)
    }

    fn report(candidate: &Exports) -> &rooms::doors::Report {
        &candidate.report
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    pub work_begun: WorkStart,
    pub work_done: PassageWork,
    pub publishes: PassagePublication,
    pub shaft_slide_latch: PassagePublication,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admitted {
    pub contents: rooms::doors::ContentsProgress,
    pub enemy_tiles: EnemyTileTransfer,
    pub shaft_background: super::ShaftBackground,
    pub shaft_raster: ShaftRaster,
    pub room_hdma: RoomHdma,
    pub audio: PassageAudio,
    pub random: Option<shared_random::RandomSequence>,
    pub start: super::arrival::Readiness,
}

pub use session::modes::WorkStart;

impl Timing {
    #[must_use]
    pub const fn publishes(&self) -> bool {
        self.publishes.publishes()
    }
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageAudio {
    pub shaft_reply: Option<sound::audio::Request>,
    pub sounds_sent: PassageSounds,
    pub music: sound::MusicReply,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub doors: Doors,
    pub room: Room,
    pub station: types::StationId,
    pub map_room: hud::Room,
}

pub struct PassageCheckpoint {
    room: RoomCheckpoint,
    doors: Doors,
    station: types::StationId,
    map_room: hud::Room,
    samus: player::State,
    camera: camera::Camera,
    exposure: camera::ExposureState,
    palette: Palettes,
}

impl super::State {
    pub fn passage_checkpoint(&self) -> Result<PassageCheckpoint, canonical::EncodeError> {
        let passage = &self.passage;
        Ok(PassageCheckpoint {
            room: passage.room.checkpoint()?,
            doors: passage.doors.clone(),
            station: passage.station,
            map_room: passage.map_room,
            samus: self.samus.clone(),
            camera: self.camera,
            exposure: self.exposure,
            palette: self.palette.clone(),
        })
    }

    pub fn restore_passage(
        &mut self,
        checkpoint: &PassageCheckpoint,
    ) -> Result<(), canonical::DecodeError> {
        self.passage.room.restore(&checkpoint.room)?;
        self.passage.doors.clone_from(&checkpoint.doors);
        self.passage.station = checkpoint.station;
        self.passage.map_room = checkpoint.map_room;
        self.samus = checkpoint.samus.clone();
        self.camera = checkpoint.camera;
        self.exposure = checkpoint.exposure;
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
        scene: Scene,
        inputs: &super::Work<'_>,
    ) -> Result<Exports, Fault> {
        let content = inputs.content;
        let world = &content.rooms.world;
        let door_cells = room_loading::door_cells(
            &content.loader,
            self.room.id,
            &self.room.blocks.cells,
            &self.room.content,
        )
        .map_err(Fault::Load)?;
        let play = FrameOfPlay {
            reached: her
                .outcome
                .as_ref()
                .map(|outcome| outcome.reached.as_slice())
                .unwrap_or_default(),
            door_cells: &door_cells,
            here_dark: room_loading::items_dark(world, self.room.id).map_err(Fault::Load)?,
        };
        let exports = self.doors.clone().step(
            scene,
            &inputs
                .passing
                .doors_inputs(play, inputs.timer, (&self.room.music, content)),
            &inputs.rules.doors,
        );
        if let Some(through) = exports.doors().doorway()
            && room_loading::area_entered(&content.loader, through).map_err(Fault::Load)?
                != self.room.area
        {
            return Err(Fault::NewArea);
        }
        Ok(exports)
    }
}

impl super::State {
    fn publish_tileset(
        &mut self,
        room_video: &mut RoomVideo,
        tileset: TilesetId,
        (content, display): (&Content, super::RoomDisplay),
    ) -> Result<(), Fault> {
        let sheet = content
            .rooms
            .tilesets
            .get(tileset)
            .map(|tileset| &tileset.sheet)
            .ok_or(Fault::Load(LoadFault::Tileset))?;
        room_video
            .tileset(sheet, display)
            .ok_or(Fault::Load(LoadFault::Tileset))?;
        self.passage.room.tileset = Some(tileset);
        Ok(())
    }

    pub(super) fn passage_video(
        &mut self,
        room_video: &mut RoomVideo,
        (taken, admitted): (Option<&Taken>, &Admitted),
        (content, display): (&Content, super::RoomDisplay),
    ) -> Result<(), Fault> {
        let graphics = content.graphics.as_deref();
        let room = &self.passage.room;
        match admitted.room_hdma {
            RoomHdma::Reset => display.stage(|| room_video.reset_ridley_main_screen()),
            RoomHdma::RidleyMainScreenComplete
                if room.id == data::assets::world::rooms::CERES_RIDLEY_ROOM =>
            {
                let program = graphics
                    .ok_or(Fault::Actor(ActorFault::RIDLEY_MAIN_SCREEN))?
                    .ridley_main_screen;
                display.stage(|| room_video.finish_ridley_main_screen(program));
            }
            RoomHdma::Hold | RoomHdma::RidleyMainScreenComplete => {}
        }
        let raster_needed = admitted.shaft_raster == ShaftRaster::Finished
            && room.entry.haze == shaft_entry::Haze::Red
            && room.entry.view.room.has_split();
        let raster = if raster_needed {
            Some(
                &graphics
                    .ok_or(Fault::Actor(ActorFault::SHAFT_RASTER))?
                    .shaft_raster,
            )
        } else {
            None
        };
        if let Some(tileset) = taken.map(|taken| taken.uploads) {
            self.publish_tileset(room_video, tileset, (content, display))?;
        } else {
            self.finish_shaft_background(
                (room_video, display),
                admitted.shaft_background,
                graphics
                    .map(|graphics| graphics.shaft_effects.as_slice())
                    .unwrap_or_default(),
            )?;
        }
        if admitted.enemy_tiles == EnemyTileTransfer::Published {
            room_video
                .install_door_enemy_tiles(display)
                .ok_or(Fault::DoorEnemyGraphics)?;
        }
        if let Some(raster) = raster {
            room_video.finish_shaft_hdma(display, raster);
        }
        Ok(())
    }

    fn finish_shaft_background(
        &mut self,
        (room_video, display): (&mut RoomVideo, super::RoomDisplay),
        work: super::ShaftBackground,
        effects: &[u16],
    ) -> Result<(), Fault> {
        if !self.passage.room.entry.view.affine() {
            return Ok(());
        }
        let mut background = self.room_tiles;
        background.advance(work);
        if background != self.room_tiles {
            background
                .install_background(&mut room_video.video, effects, display)
                .ok_or(Fault::Load(LoadFault::Tileset))?;
            self.room_tiles = background;
        }
        Ok(())
    }

    pub(super) fn finish_passage(&mut self, doors: Doors, report: &rooms::doors::Report) {
        self.passage.doors = doors;
        let view = &mut self.passage.room.entry.view.room;
        *view = rooms::shaft_entry::view::after_passage_cut(*view, report);
        if report.runs[rooms::doors::Activity::Blocks] {
            self.passage.room.entry.run_blocks();
        }
    }

    pub fn load_whole_at_seed(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, super::frame::State, &Progress),
        through: types::DoorwayId,
        (content, rules): (&Content, &Rules),
    ) -> Result<(), Fault> {
        let ready = self.next_room(through, (progress, content), (&self.palette, clock.random))?;
        if ready.loaded.arrival.random != clock.random {
            return Err(Fault::FamiliesDrawAtSeed);
        }
        let mut enemies = super::station::Enemies::none(self.quake);
        let (taken, palette, _) =
            self.passage
                .install(ready, room_video, (content, super::RoomDisplay::Encode))?;
        self.quake = self.passage_quake(
            enemies.quake,
            (None, taken.placed.ridley.as_ref()),
            (content, rules),
        );
        self.station.passed(&mut enemies, Some(taken));
        self.palette = palette;
        Ok(())
    }

    pub(super) fn load_passage_room(
        &mut self,
        (room_video, progress, display): (&mut RoomVideo, &Progress, super::RoomDisplay),
        load: Option<rooms::doors::PendingRoomLoad<'_>>,
        (content, carry): (
            &Content,
            (&mut Palettes, &mut shared_random::RandomSequence),
        ),
    ) -> Result<Option<Taken>, Fault> {
        let (palette, random) = carry;
        let ready = play::passage_load_handoff(load, |doorway| {
            let mut ready = self.next_room(doorway, (progress, content), (palette, *random))?;
            Ok(play::LoadedPassageRoom {
                completion: ready.loaded.arrival.completion.take(),
                output: ready,
            })
        })
        .map_err(|refusal| refusal.fold(std::convert::identity, Fault::RoomLoadCompletion))?;
        let Some(ready) = ready else {
            return Ok(None);
        };
        let (taken, colours, sequence) =
            self.passage
                .install(ready, room_video, (content, display))?;
        *palette = colours;
        *random = sequence;
        Ok(Some(taken))
    }

    fn next_room(
        &self,
        through: types::DoorwayId,
        (progress, content): (&Progress, &Content),
        carry: (&Palettes, shared_random::RandomSequence),
    ) -> Result<PassageArrival, Fault> {
        let turn = LoadTurn {
            load: RoomLoad::Passage {
                doorway: through,
                work_starts: rooms::doors::Phase::POPULATION_WORK_STARTS,
            },
            content: &content.loader,
            owner_sets: &content.owner_sets,
            run: progress,
        };
        let here = &self.passage.room;
        let mut ready = load(
            &turn,
            (here.blocks.screens.kinds, here.entry.view),
            carry,
            (&content.ceres_colours, self.station.stage),
        )?;
        let version = room_loading::version(&content.rooms.world, ready.arrival.destination)
            .ok_or(Fault::Load(LoadFault::Room(through)))?;
        ready.room.entry.displayed = here.entry.displayed;
        ready.room.entry.fetched().map_err(Fault::Load)?;
        super::room_video::show_affine(&mut ready.room.entry);
        ready.room.tileset = here.tileset;
        Ok(PassageArrival {
            loaded: ready,
            enemy_tiles: version.door_enemy_tiles.clone(),
        })
    }
}

struct PassageArrival {
    loaded: LoadedRoom,
    enemy_tiles: Vec<data::assets::actors::DoorEnemyTiles>,
}

impl State {
    fn install(
        &mut self,
        ready: PassageArrival,
        room_video: &mut RoomVideo,
        (content, display): (&Content, super::RoomDisplay),
    ) -> Result<(Taken, Palettes, shared_random::RandomSequence), Fault> {
        let loaded = ready.loaded;
        let placed = Placed::build(loaded.placing, &loaded.room.entry.view)?;
        if placed.shaft_placement.is_some() {
            let art = &content.graphics.as_deref().ok_or(Fault::Escape)?.shaft;
            super::room_video::ShaftOverlay::install(&mut room_video.video, art, display)
                .ok_or(Fault::Escape)?;
        }
        room_video.room_loaded(ready.enemy_tiles);
        self.room = loaded.room;
        self.map_room = loaded.map;
        let taken = Taken {
            placed,
            uploads: loaded.arrival.tileset,
        };
        Ok((taken, loaded.arrival.palettes, loaded.arrival.random))
    }
}

pub struct LoadedRoom {
    pub room: Room,
    pub(super) map: hud::Room,
    pub(super) arrival: rooms::loader::RoomArrival,
    pub(super) placing: PopulationPlacement,
}

pub fn load(
    turn: &LoadTurn<'_>,
    (screens, mut view): (
        [types::ScreenKind; tilemap::SCREEN_COUNT],
        shaft_entry::View,
    ),
    carry: (&Palettes, shared_random::RandomSequence),
    (ceres_colours, stage): (&actors::population::placing::PopulationColourSets, Stage),
) -> Result<LoadedRoom, Fault> {
    let station = super::station::progress_at(stage, turn.run);
    let (parts, placing) = turn
        .resolve(
            carry,
            rooms::ceres_setup::haze_colour(station.ridley),
            |population| answer_population(population, station, ceres_colours),
        )
        .map_err(Fault::RoomLoad)?
        .ok_or(Fault::NewGame)?;
    let built = play::RoomEntry::build(parts, screens, view.room);
    let arrival = built.arrival;
    view.room = built.view;
    let entry = shaft_entry::State::loaded(view, built.slopes, built.setup, arrival.haze)
        .map_err(Fault::Load)?;
    Ok(LoadedRoom {
        room: Room {
            id: arrival.destination.room,
            area: built.area,
            entered_through: arrival.completion.as_ref().map(|load| load.doorway),
            tileset: Some(arrival.tileset),
            entry,
            blocks: built.blocks,
            content: built.content,
            enemies: Vec::new(),
            camera: built.camera,
            music: built.music,
        },
        map: built.map,
        arrival,
        placing,
    })
}

pub(super) struct Taken {
    pub(super) placed: Placed,
    uploads: TilesetId,
}

pub(super) fn write_jump_history(
    drawn: &mut player::State,
    visit: play::JumpHistoryVisit,
    jump: player::movement::JumpButton,
) {
    let play::JumpHistoryVisit::Offered = visit else {
        return;
    };
    drawn.passage_draw(jump);
}

pub(super) struct Placed {
    pub(super) shaft_placement: Option<actors::shaft::overlay::OverlayPlacement>,
    pub(super) actors: StationActors,
    pub(super) supplementary: actors::SupplementaryActors,
    pub(super) station: actors::population::roster::StationProgress,
    pub(super) vents: Vec<actors::vent::Vent>,
    pub(super) ridley: Option<actors::bosses::ridley::RidleyPlacing>,
    pub(super) shaft: Option<super::shaft::EscapeShaft>,
}

impl Placed {
    pub(super) fn build(
        placing: PopulationPlacement,
        view: &shaft_entry::View,
    ) -> Result<Self, Fault> {
        let mut placed = Self {
            shaft_placement: None,
            actors: placing.actors,
            supplementary: placing.supplementary,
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
                PlacedActor::Door(_) => (),
            }
        }
        if let Some(placement) = overlay {
            placed.shaft = Some(super::shaft::EscapeShaft::place(
                view,
                placement.overlay,
                mounted,
            )?);
            placed.shaft_placement = Some(placement);
        }
        Ok(placed)
    }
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

impl Passing {
    pub(super) const fn doors_inputs<'a>(
        &'a self,
        play: FrameOfPlay<'a>,
        timer_running: PassageTimer,
        (room_music, content): (&'a RoomMusic, &Content),
    ) -> rooms::doors::Inputs<'a> {
        rooms::doors::Inputs {
            play,
            turn_ready: self.timing.work_done,
            contents: self.admitted.contents,
            publishes: self.timing.publishes,
            sounds_sent: self.admitted.audio.sounds_sent,
            timer_running,
            doorway: None,
            escape: rooms::doors::EscapeContext::NoEscape,
            groups: content.colour_groups,
            music_reply: &self.admitted.audio.music,
            room_music,
        }
    }
}

pub(super) const OUT_OF_PLAY: FrameOfPlay<'static> = FrameOfPlay {
    reached: &[],
    door_cells: &[],
    here_dark: rooms::doors::ItemVisibility::Visible,
};
