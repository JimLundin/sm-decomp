//! Her room, its doors to other rooms, and the passage through them.
//!
//! A frame whose moves reach a door to a room plays out whole, and the passage starts on the
//! next. As each of the passage's calls is done, the room's loading loads its part of the next
//! room; building it replaces her room: what her moves meet, its doors to other rooms and the
//! camera's room. Fetching the next room's contents lets the last room's Ceres actors go and
//! places its own.

use super::samus::Her;
use super::{Content, Fault, Rules};
use crate::production::connected::inputs::CameraInputs;
use crate::production::room_loading::{self, CeresActors};
use crate::production::shaft_entry;
use types::{Pair, Parts};
use world_doors::{Arrival, Doors, Exports, FrameOfPlay, Palette, Passage, Phase, RoomCall, Scene};
use world_shaft_entry::view::ViewStep;

/// What play reads of the room she is in: what her moves meet, its cells as they stand, and
/// the camera's room. A passage's building of the next room replaces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// The room selected by the loader.
    pub id: data::id::RoomId,
    /// The area of the built room.
    pub area: data::room::Area,
    /// The entrance that built this room, if it was entered through a doorway.
    pub entered_through: Option<data::id::DoorwayId>,
    /// The loaded version’s tileset, when room graphics are admitted.
    pub tileset: Option<data::id::TilesetId>,
    /// The built level and the room setup carried through the passage.
    pub entry: shaft_entry::State,
    /// The blocks' cells, the room's blocks content and the boxes of its solid actors other than
    /// the Ceres doors: with `places` and `screens`, the blocks' State.
    pub geometry: crate::production::world::MovementWorld,
    /// The blocks' places.
    pub places: world_blocks::Places,
    /// The blocks' 50 screens, which the camera reads and the next room keeps past its own.
    pub screens: world_blocks::Screens,
    /// Its screens, size and scrollers.
    pub camera: CameraInputs,
}

/// What a frame brings the doors from owners outside this loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passing {
    /// The platform's: a frame of work begins in this frame, the last one's work done.
    pub work_begun: bool,
    /// The platform's: the passage's work in progress is done by this frame's end.
    pub work_done: bool,
    /// The platform publishes the current prepared picture and counts its frame.
    pub publishes: bool,
    /// Actor loading reached at the interrupted cut of an escape-shaft fetch.
    pub actor_fetch: ActorFetch,
    /// The destination's complete set of interrupted object transfers has now reached VRAM.
    pub enemy_tiles: EnemyTileTransfer,
    /// Completed background work while the shaft contents are fetched.
    pub shaft_background: super::room_tiles::ShaftBackground,
    /// The beam's progress on the return room's visible HDMA tables.
    pub shaft_raster: ShaftRaster,
    /// The observed work boundary of the direct room effects.
    pub room_hdma: RoomHdma,
    /// Audio's answers.
    pub audio: PassageAudio,
    /// The random numbers' owner's, where this loop doesn't own every draw: the game's random
    /// number as the last frame left it, which replaces the one State carries. None where
    /// State's own is the game's. The frame draws it once as its work begins.
    pub random: Option<types::RandomSequence>,
    /// The start's loading's, with the platform's lag: whether a new game's start is made ready
    /// this frame.
    pub start: super::arrival::Readiness,
}

/// Progress of the doorway's direct transfers of enemy graphics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyTileTransfer {
    /// The cut has not reached the complete transfer.
    Waiting,
    /// The cut follows the last transferred word.
    Published,
}

/// Whether the first visible pass has completed the return shaft's HDMA tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftRaster {
    /// The complete raster has not reached the cut.
    Pending,
    /// The raster is finished and the door transition is ready for its first fade turn.
    Finished,
}

/// A platform interval that affects Ridley's direct main-screen channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomHdma {
    /// No relevant room effect work reached this cut.
    Hold,
    /// The next room reset its effect channels before decoding level data.
    Reset,
    /// The visible beam reached the terminator of the active Ridley table.
    RidleyMainScreenComplete,
}

/// How much actor loading the platform permitted before the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorFetch {
    /// First slot whose old actor has not yet been retired.
    Clearing(usize),
    /// All old slots are clear and the species graphics have been prepared.
    Graphics,
    /// Cleared the old actors; destination placement can run.
    Place,
}

/// What audio answers the passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageAudio {
    /// The Ambient reply at the CPU service opportunity, if it runs in this cut.
    pub shaft_reply: Option<types::audio::Request>,
    /// Every sound request so far has been sent.
    pub sounds_sent: bool,
    /// No track waits in the queue of tracks.
    pub music_ready: bool,
}

/// Her room, and play or a passage under way, carried frame to frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// Play, or a passage under way with the door she goes through.
    pub doors: Doors,
    /// Static setup has run while the loader is retiring the previous population.
    pub awaiting_actors: bool,
    /// What play reads of her room.
    pub room: Room,
    /// The station selector carried across ordinary passages.
    pub station: types::StationId,
    /// Where her room sits on her map.
    pub map_room: interface_hud::Room,
}

impl State {
    /// The doorway of the door the passage under way holds, if one is.
    #[must_use]
    pub const fn held(&self) -> Option<data::id::DoorwayId> {
        held(self.doors)
    }

    /// The doors' step at the end of a frame of play: the cells `her` moves reached, the room's
    /// door cells as its cells stand and `countdown_begun` whether the escape countdown has
    /// begun as the HUD's frame leaves it.
    ///
    /// # Errors
    /// [`Fault::NewArea`] when the door she goes through leads into another area, and a room or
    /// doorway the world lacks.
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
        let door_cells =
            room_loading::door_cells(world, self.room.id, &self.room.entry).map_err(Fault::Load)?;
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

    /// After a passage's frame leaves the doors at `doors`, with the room its building gave, if
    /// any: once play goes on, her room is the one the door she went through leads to.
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

/// The doorway of the door `doors` holds while a passage is under way.
const fn held(doors: Doors) -> Option<data::id::DoorwayId> {
    match doors {
        Doors::Play => None,
        Doors::Passing(passage) => Some(data::id::DoorwayId(passage.door.doorway.0)),
    }
}

/// Where the room `through` leads to sits on her map, as the HUD reads it.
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
        match passing.room_hdma {
            RoomHdma::Reset => self.room_video.reset_ridley_main_screen(),
            RoomHdma::RidleyMainScreenComplete
                if destination.id == data::assets::world::rooms::CERES_RIDLEY_ROOM =>
            {
                self.room_video.finish_ridley_main_screen(
                    content.ridley_main_screen.ok_or(Fault::RidleyMainScreen)?,
                );
            }
            RoomHdma::Hold | RoomHdma::RidleyMainScreenComplete => {}
        }
        let raster = (passing.shaft_raster == ShaftRaster::Finished
            && destination.entry.haze == shaft_entry::Haze::Red
            && destination.entry.view.room.0.split != types::shaft_entry::ViewSplit::Unsplit)
            .then(|| content.shaft_raster.as_ref().ok_or(Fault::ShaftRaster))
            .transpose()?;
        if report.call == Some(RoomCall::FetchTiles) {
            self.publish_tileset(report.call, content)?;
        } else {
            self.finish_shaft_background(
                loaded.room.as_ref(),
                passing.shaft_background,
                &content.shaft_effects,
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

    /// Commit the built room, partial population and block-script turn together.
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
            let art = content.shaft_overlay_art.as_ref().ok_or(Fault::Escape)?;
            super::room_video::ShaftOverlay::publish(&mut self.room_video.video, art)
                .ok_or(Fault::Escape)?;
        }
        Ok(loaded)
    }

    /// What the passage's call `call` loads of the next room, as its work is done: the colours
    /// it sets, the room it builds and the Ceres actors it places.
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
            // The passage lets the room's line effects go as it takes the arrival.
            Some(RoomCall::LeaveRoom) => {
                let mut room = self.passage.room.clone();
                room.entry.view.step(ViewStep::LineEffectsReleased);
                loaded.room = Some(room);
            }
            // Building the next room replaces what play reads of hers.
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
            // The next room's contents let the last room's Ceres actors go and place its own.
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

/// Darkening draws report with completed work. Brightening reaches its history-writing draw
/// when work begins, which can precede the cut that advances the fade.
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

/// What the passage loaded from the next room.
pub(super) struct Loaded {
    pub(super) awaiting_actors: bool,
    /// The room building it gives, which replaces hers.
    pub(super) room: Option<Room>,
    /// The Ceres actors fetching its contents places, which replace the last room's.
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
            )
            .map_err(Fault::Load)?;
            self.shaft = Some(shaft);
            self.shaft_placement = Some(placement);
        }
        self.actors = Some(actors);
        self.awaiting_actors = false;
        Ok(())
    }
}

/// As the colours come up, the enemies run before the fade takes its step, so the beacon's
/// colours go in first; that frame of work runs them whenever its work is done.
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

/// What the passage moves, as the frame before left it.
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

/// What the doors read this frame: what her frame of play reached, whether the HUD's escape
/// countdown has begun, the held door's doorway's arrival and their neighbours' answers.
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

/// What a passage's frame brings the touch: the doors read none of it while passing.
pub(super) const OUT_OF_PLAY: FrameOfPlay<'static> = FrameOfPlay {
    reached: &[],
    door_cells: &[],
    here_dark: false,
};
