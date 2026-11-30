use super::samus::Her;
use super::{Content, Fault, Rules};
use crate::production::connected::inputs::CameraInputs;
use crate::production::room_loading::{self, CeresActors};
use crate::production::shaft_entry;
use types::{Pair, Parts};
use world_doors::{Arrival, Doors, Exports, FrameOfPlay, Palette, Passage, Phase, RoomCall, Scene};
use world_shaft_entry::view::ViewStep;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub id: data::id::RoomId,
    pub area: data::room::Area,
    pub entered_through: Option<data::id::DoorwayId>,
    pub tileset: Option<data::id::TilesetId>,
    pub entry: shaft_entry::State,
    pub geometry: crate::production::world::MovementWorld,
    pub places: world_blocks::Places,
    pub screens: world_blocks::Screens,
    pub camera: CameraInputs,
}

pub struct RoomCheckpoint(Vec<u8>);

impl Room {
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
    pub actor_fetch: ActorFetch,
    pub enemy_tiles: EnemyTileTransfer,
    pub shaft_background: super::room_tiles::ShaftBackground,
    pub shaft_raster: ShaftRaster,
    pub room_hdma: RoomHdma,
    pub audio: PassageAudio,
    pub random: Option<types::RandomSequence>,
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
pub enum ActorFetch {
    Clearing(usize),
    Graphics,
    Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageAudio {
    pub shaft_reply: Option<types::audio::Request>,
    pub sounds_sent: bool,
    pub music_ready: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub doors: Doors,
    pub awaiting_actors: bool,
    pub room: Room,
    pub station: types::StationId,
    pub map_room: interface_hud::Room,
}

pub struct PassageCheckpoint {
    room: RoomCheckpoint,
    doors: Doors,
    awaiting_actors: bool,
    station: types::StationId,
    map_room: interface_hud::Room,
    samus: super::samus::State,
    camera: world_camera::Camera,
    palette: Palette,
}

impl super::State {
    #[must_use]
    pub fn passage_checkpoint(&self) -> PassageCheckpoint {
        let passage = &self.passage;
        PassageCheckpoint {
            room: passage.room.checkpoint(),
            doors: passage.doors,
            awaiting_actors: passage.awaiting_actors,
            station: passage.station,
            map_room: passage.map_room,
            samus: self.samus.clone(),
            camera: self.camera,
            palette: self.palette,
        }
    }

    pub fn restore_passage(
        &mut self,
        checkpoint: &PassageCheckpoint,
    ) -> Result<(), canonical::DecodeError> {
        self.passage.room.restore(&checkpoint.room)?;
        self.passage.doors = checkpoint.doors;
        self.passage.awaiting_actors = checkpoint.awaiting_actors;
        self.passage.station = checkpoint.station;
        self.passage.map_room = checkpoint.map_room;
        self.samus = checkpoint.samus.clone();
        self.camera = checkpoint.camera;
        self.palette = checkpoint.palette;
        Ok(())
    }
}

impl State {
    #[must_use]
    pub const fn held(&self) -> Option<data::id::DoorwayId> {
        held(self.doors)
    }

    pub(super) fn in_play(
        &self,
        her: &Her,
        countdown_begun: bool,
        scene: &Scene,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<Exports, Fault> {
        let world = &content.rooms.world;
        let door_cells = room_loading::door_cells(world, self.room.id, &self.room.geometry)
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
            *scene,
            &doors_inputs(play, countdown_begun, None, passing, content),
            &rules.doors,
        );
        if let Some(through) = held(exports.doors)
            && room_loading::area_entered(world, through).map_err(Fault::Load)? != self.room.area
        {
            return Err(Fault::NewArea);
        }
        Ok(exports)
    }

    pub(super) fn passed(&mut self, doors: Doors, room: Option<Room>, content: &Content) {
        if let Some(room) = room {
            self.room = room;
        }
        let through = self.held();
        self.doors = doors;
        if self.doors == Doors::Play
            && let Some(room) = through.and_then(|through| map_room(content, through))
        {
            self.map_room = room;
        }
    }
}

const fn held(doors: Doors) -> Option<data::id::DoorwayId> {
    match doors {
        Doors::Play => None,
        Doors::Passing(passage) => Some(data::id::DoorwayId(passage.door.doorway.0)),
    }
}

pub(super) fn map_room(
    content: &Content,
    through: data::id::DoorwayId,
) -> Option<interface_hud::Room> {
    let world = &content.rooms.world;
    world
        .doorway(through)
        .and_then(|doorway| world.room(doorway.room))
        .map(room_loading::map_room)
}

impl super::State {
    pub(super) fn publish_tileset(
        &mut self,
        call: Option<RoomCall>,
        content: &Content,
    ) -> Result<(), Fault> {
        if call == Some(RoomCall::FetchTiles)
            && let Some(through) = self.passage.held()
        {
            let sheet = room_loading::tileset_sheet(&content.rooms, through, &self.progress)
                .map_err(Fault::Load)?;
            self.room_video
                .tileset(sheet)
                .ok_or(Fault::Load(room_loading::LoadFault::Tileset))?;
        }
        Ok(())
    }

    pub(super) fn load_passage_contents(
        &mut self,
        report: &world_doors::Report,
        passing: &Passing,
        content: &Content,
        palette: &mut Palette,
        random: &mut types::RandomSequence,
    ) -> Result<Loaded, Fault> {
        let loaded = self.load_with_overlay(report.call, passing, content, palette, random)?;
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
            && destination.entry.view.room.split != types::shaft_entry::ViewSplit::Unsplit)
            .then(|| {
                graphics
                    .map(|graphics| &graphics.shaft_raster)
                    .ok_or(Fault::ShaftRaster)
            })
            .transpose()?;
        if report.call == Some(RoomCall::FetchTiles) {
            self.publish_tileset(report.call, content)?;
        } else {
            self.finish_shaft_background(
                loaded.room.as_ref(),
                passing.shaft_background,
                graphics.map_or(&[], |graphics| graphics.shaft_effects.as_slice()),
            )?;
        }
        if passing.enemy_tiles == EnemyTileTransfer::Published
            && let Some(through) = self.passage.held()
        {
            let tiles = room_loading::door_enemy_tiles(&content.rooms, through, &self.progress)
                .map_err(Fault::Load)?;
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
                    .ok_or(Fault::Load(room_loading::LoadFault::Tileset))?;
                self.room_tiles = background;
            }
        }
        Ok(())
    }

    pub(super) fn finish_passage(
        &mut self,
        exports: &Exports,
        loaded: Loaded,
        passing: &Passing,
        content: &Content,
    ) {
        self.passage.passed(exports.doors, loaded.room, content);
        self.passage.awaiting_actors = loaded.awaiting_actors;
        if loaded.awaiting_actors {
            match passing.actor_fetch {
                ActorFetch::Clearing(first_live) => self.station.cleared_before(first_live),
                ActorFetch::Graphics => self.station.leave(boss_ceres_ridley::Clearing::Whole),
                ActorFetch::Place => {}
            }
        }
        if exports.report.runs[world_doors::Activity::Blocks] {
            self.passage.room.entry.run_blocks();
        }
    }

    pub(super) fn load_with_overlay(
        &mut self,
        call: Option<RoomCall>,
        passing: &Passing,
        content: &Content,
        palette: &mut Palette,
        random: &mut types::RandomSequence,
    ) -> Result<Loaded, Fault> {
        let loaded = self.load(call, passing, content, palette, random)?;
        if loaded.shaft_placement.is_some() {
            let art = &content.graphics.as_deref().ok_or(Fault::Escape)?.shaft;
            super::room_video::ShaftOverlay::publish(&mut self.room_video.video, art)
                .ok_or(Fault::Escape)?;
        }
        Ok(loaded)
    }

    pub(super) fn load(
        &self,
        call: Option<RoomCall>,
        passing: &Passing,
        content: &Content,
        palette: &mut Palette,
        random: &mut types::RandomSequence,
    ) -> Result<Loaded, Fault> {
        let mut loaded = Loaded {
            room: None,
            actors: None,
            shaft: None,
            shaft_placement: None,
            awaiting_actors: self.passage.awaiting_actors,
        };
        let Some(through) = self.passage.held() else {
            return Ok(loaded);
        };
        let run = room_loading::Run {
            progress: &self.progress,
            ceres: self.station.stage,
        };
        if call != Some(RoomCall::FetchContents) {
            room_loading::load(call, through, run, &content.rooms, palette).map_err(Fault::Load)?;
        }
        match call {
            Some(RoomCall::LeaveRoom) => {
                let mut room = self.passage.room.clone();
                room.entry.view.step(ViewStep::LineEffectsReleased);
                loaded.room = Some(room);
            }
            Some(RoomCall::BuildRoom(_)) => {
                let mut room = room_loading::room(
                    through,
                    run,
                    &content.rooms,
                    &self.passage.room.screens.kinds,
                )
                .map_err(Fault::Load)?;
                room.entry.view = self.passage.room.entry.view;
                room.entry.view.step(ViewStep::RoomBuilt);
                room.entry.displayed = self.passage.room.entry.displayed;
                loaded.room = Some(room);
            }
            Some(RoomCall::FetchContents) => {
                let setup = room_loading::setup(&content.rooms, through, run.progress)
                    .map_err(Fault::Load)?;
                let mut room = self.passage.room.clone();
                let closed = room.entry.fetch(setup).map_err(Fault::Load)?;
                super::room_video::show_affine(&mut room.entry);
                for at in closed {
                    room.geometry
                        .close(at)
                        .ok_or(Fault::Load(room_loading::LoadFault::Geometry))?;
                }
                if through == data::assets::world::doorways::RIDLEY_TO_ESCAPE_58
                    || (setup.door == data::assets::world::DoorRule::ToCeresElevatorShaft
                        && setup.room.closing_anchor().is_some())
                {
                    loaded.awaiting_actors = true;
                } else {
                    room_loading::load(call, through, run, &content.rooms, palette)
                        .map_err(Fault::Load)?;
                    loaded.actors = Some(
                        room_loading::ceres_actors(through, run, &content.rooms, random)
                            .map_err(Fault::Load)?,
                    );
                }
                loaded.room = Some(room);
            }
            None
            | Some(
                RoomCall::DrawTopRow
                | RoomCall::FetchTiles
                | RoomCall::AnimateTiles
                | RoomCall::PlayMusic
                | RoomCall::ReadLiquid,
            ) => {}
        }
        if loaded.awaiting_actors {
            room_loading::fetch_palette(through, run, &content.rooms, palette, passing.actor_fetch)
                .map_err(Fault::Load)?;
        }
        if loaded.awaiting_actors && passing.actor_fetch == ActorFetch::Place {
            loaded.place_actors(through, run, &self.passage.room, content, palette, random)?;
        }
        Ok(loaded)
    }
}

pub(super) fn draws_jump(doors: Doors, passing: &Passing, report: &world_doors::Report) -> bool {
    if matches!(
        doors,
        Doors::Passing(Passage {
            phase: Phase::Brightening(_),
            ..
        })
    ) {
        passing.work_begun
    } else {
        report.runs[world_doors::Activity::Drawn]
    }
}

pub(super) struct Loaded {
    pub(super) awaiting_actors: bool,
    pub(super) room: Option<Room>,
    pub(super) actors: Option<CeresActors>,
    pub(super) shaft: Option<super::shaft::EscapeShaft>,
    pub(super) shaft_placement: Option<boss_ceres_ridley::OverlayPlacement>,
}

impl Loaded {
    fn place_actors(
        &mut self,
        through: data::id::DoorwayId,
        run: room_loading::Run<'_>,
        room: &Room,
        content: &Content,
        palette: &mut Palette,
        random: &mut types::RandomSequence,
    ) -> Result<(), Fault> {
        let view = &self.room.as_ref().unwrap_or(room).entry.view;
        let setup =
            room_loading::setup(&content.rooms, through, run.progress).map_err(Fault::Load)?;
        let shaft_arrival = setup.door == data::assets::world::DoorRule::ToCeresElevatorShaft
            && view.affine()
            && content.shaft_track.is_some()
            && run.ceres == boss_ceres_ridley::Stage::Escape;
        let mut actors = if shaft_arrival {
            room_loading::ceres_shaft_actors(through, run, &content.rooms, view, random)
        } else {
            room_loading::ceres_actors(through, run, &content.rooms, random)
        }
        .map_err(Fault::Load)?;
        if shaft_arrival {
            let (shaft, placement) =
                super::shaft::EscapeShaft::place(view, run.ceres, &mut actors)?;
            room_loading::door_goal(
                placement.door_colours,
                &content.rooms.actors,
                &mut palette.goal,
            );
            self.shaft = Some(shaft);
            self.shaft_placement = Some(placement);
        }
        self.actors = Some(actors);
        self.awaiting_actors = false;
        Ok(())
    }
}

pub(super) const fn enemies_run_before_fade(doors: Doors, passing: &Passing) -> bool {
    passing.work_done && is_brightening(doors)
}

pub(super) const fn is_brightening(doors: Doors) -> bool {
    matches!(
        doors,
        Doors::Passing(Passage {
            phase: Phase::Brightening(_),
            ..
        })
    )
}

pub(super) fn scene(
    samus: &samus_movement::Samus,
    camera: &world_camera::Camera,
    palette: &Palette,
) -> Scene {
    Scene {
        her: samus.position,
        seen: Pair {
            x: camera.seen().x.pixel(),
            y: camera.seen().y.pixel(),
        },
        camera: camera.position(),
        palette: *palette,
    }
}

pub(super) const fn doors_inputs<'a>(
    play: FrameOfPlay<'a>,
    countdown_begun: bool,
    doorway: Option<Arrival>,
    passing: &Passing,
    content: &Content,
) -> world_doors::Inputs<'a> {
    world_doors::Inputs {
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
