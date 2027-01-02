use super::{Content, Fault, Rules};
use crate::production::played::room_video::RoomVideo;
use crate::production::room_loading::{self, LoadFault};
use crate::production::shaft_entry;
use actors::population::stage::Stage;
use actors::{PopulationPlacement, answer_population};
use player::PlayerReport;
use render::Palettes;
use rooms::doors::{
    Doors, Exports, FrameOfPlay, PassagePublication, PassageSounds, PassageTimer, PassageWork,
    RoomMusic, Scene,
};
use rooms::loader::{LoadCarry, LoadTurn, RoomId, RoomLoad, TilesetId};
use session::progress::Progress;
use types::{Pair, Parts};

pub const NO_MUSIC_NAMED: RoomMusic = RoomMusic {
    set: None,
    track: None,
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub id: RoomId,
    pub version: session::progress::Version,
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

pub struct RoomCheckpoint {
    bytes: canonical::CheckpointBytes,
}

impl Room {
    pub(crate) const fn destination(&self) -> rooms::loader::RoomVersion {
        rooms::loader::RoomVersion {
            room: self.id,
            version: self.version,
        }
    }

    pub fn checkpoint(&self) -> Result<RoomCheckpoint, canonical::EncodeError> {
        canonical::try_to_bytes(self).map(|bytes| RoomCheckpoint { bytes })
    }

    const fn uploaded(&mut self, tileset: TilesetId) {
        self.tileset = Some(tileset);
    }

    pub fn restore(&mut self, checkpoint: &RoomCheckpoint) -> Result<(), canonical::DecodeError> {
        *self = canonical::from_bytes(&checkpoint.bytes)?;
        Ok(())
    }

    pub(in crate::production) fn owner_sets<'a>(
        &self,
        content: &'a Content,
    ) -> Result<&'a render::OwnerSets, Fault> {
        let selected = self.destination();
        let plan = content
            .loader
            .version_plan(selected)
            .map_err(Fault::RoomLoad)?;
        Ok(&plan.owner_sets)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passing {
    pub timing: Timing,
    pub admitted: Admitted,
}

pub(super) struct PassageHandoff<'a> {
    pub(super) room_video: &'a mut RoomVideo,
    pub(super) video: super::PassageVideo,
    pub(super) content: &'a Content,
    pub(super) owners: &'a mut super::station::OwnerInputs,
}

pub(super) struct ExportTurn<'a> {
    pub(super) state: &'a super::State,
    pub(super) passing: &'a Passing,
    pub(super) content: &'a Content,
    pub(super) rules: &'a Rules,
}

impl ExportTurn<'_> {
    pub(super) fn export(
        self,
        doors: &Doors,
        fade: PassageWork,
        inputs: &mut super::station::OwnerInputs,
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
                ..doors_inputs(DoorsTurn {
                    passing: self.passing,
                    play: OUT_OF_PLAY,
                    timer_running: super::hud::countdown_begun(&state.hud),
                    room_music: &state.passage.room.music,
                    content,
                })
            },
            &self.rules.doors,
        );
        inputs.follow_palette(&candidate.scene.palettes);
        Ok(candidate)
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
    pub blocks: tilemap::Run,
    pub contents: rooms::doors::ContentsProgress,
    pub enemy_tiles: EnemyTileTransfer,
    pub shaft_background: super::ShaftBackground,
    pub audio: PassageAudio,
    pub start: super::arrival::Readiness,
}

pub use play::RoomSoundService;
pub use session::modes::WorkStart;

impl Timing {
    pub(super) const fn ordinary_route(self) -> actors::shaft::picture::ShaftRoute {
        rooms::shaft_entry::play_route(self.work_begun)
    }

    #[must_use]
    pub const fn is_publishing(&self) -> bool {
        self.publishes.should_publish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyTileTransfer {
    Waiting,
    Published,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageAudio {
    pub service: RoomSoundService,
    pub sounds_sent: PassageSounds,
    pub music: sound::MusicReply,
}

impl PassageAudio {
    #[must_use]
    pub fn outside_passage(service: RoomSoundService) -> Self {
        Self {
            service,
            sounds_sent: PassageSounds::Sent,
            music: sound::MusicRequestState::POWER_ON.reply(),
        }
    }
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
            samus: self.samus,
            camera: self.camera,
            exposure: self.exposure,
            palette: self.palette.clone(),
        })
    }

    pub fn restore_passage(
        &mut self,
        checkpoint: &PassageCheckpoint,
    ) -> Result<(), canonical::DecodeError> {
        self.passage.restore(checkpoint)?;
        self.samus = checkpoint.samus;
        self.camera = checkpoint.camera;
        self.exposure = checkpoint.exposure;
        self.palette.clone_from(&checkpoint.palette);
        Ok(())
    }
}

impl State {
    pub(super) fn carry_doors(&mut self, doors: Doors) {
        self.doors = doors;
    }

    fn finish(&mut self, doors: Doors, report: &rooms::doors::Report) {
        self.doors = doors;
        self.room.entry.cut_after_passage(report);
        if report.runs.contains(rooms::doors::Activity::Blocks) {
            self.room.entry.run_blocks();
        }
    }

    fn restore(&mut self, checkpoint: &PassageCheckpoint) -> Result<(), canonical::DecodeError> {
        self.room.restore(&checkpoint.room)?;
        self.doors.clone_from(&checkpoint.doors);
        self.station = checkpoint.station;
        self.map_room = checkpoint.map_room;
        Ok(())
    }

    #[must_use]
    pub const fn held(&self) -> Option<types::DoorwayId> {
        self.doors.doorway()
    }

    pub(super) fn in_play(
        &self,
        samus: &PlayerReport,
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
        let reached = Vec::from_iter(
            samus
                .outcome
                .iter()
                .flat_map(player::movement::Outcome::reached_touches),
        );
        let turn = DoorsTurn {
            passing: inputs.passing,
            play: FrameOfPlay {
                reached: &reached,
                door_cells: &door_cells,
                here_dark: room_loading::items_dark(world, self.room.id).map_err(Fault::Load)?,
            },
            timer_running: inputs.timer,
            room_music: &self.room.music,
            content,
        };
        let exports = self
            .doors
            .clone()
            .step(scene, &doors_inputs(turn), &inputs.doors);
        self.kept_in_area(exports, content)
    }

    fn kept_in_area(&self, exports: Exports, content: &Content) -> Result<Exports, Fault> {
        let Some(through) = exports.doors().doorway() else {
            return Ok(exports);
        };
        let area = room_loading::area_entered(&content.loader, through).map_err(Fault::Load)?;
        if area == self.room.area {
            Ok(exports)
        } else {
            Err(Fault::NewArea)
        }
    }
}

struct PassageTiles<'a> {
    room_video: &'a mut RoomVideo,
    content: &'a Content,
    display: super::RoomDisplay,
}

impl PassageTiles<'_> {
    fn overlay(&mut self) -> Result<(), Fault> {
        let art = &self.content.graphics.as_ref().ok_or(Fault::Escape)?.shaft;
        super::room_video::install_shaft_overlay(&mut self.room_video.video, art, self.display)
    }

    fn tileset(&mut self, tileset: TilesetId) -> Result<(), Fault> {
        let sheet = self
            .content
            .rooms
            .tilesets
            .get(tileset)
            .map(|selected| &selected.sheet)
            .ok_or(Fault::Load(LoadFault::Tileset))?;
        self.room_video.tileset(sheet, self.display)
    }

    fn background(&mut self, background: super::ShaftBackground) -> Result<(), Fault> {
        let effects = self
            .content
            .graphics
            .as_ref()
            .map(|loaded| loaded.shaft_effects.as_slice())
            .unwrap_or_default();
        background
            .install_background(&mut self.room_video.video, effects, self.display)
            .map_err(|_| Fault::Load(LoadFault::Tileset))
    }

    fn door_tiles(&mut self) -> Result<(), Fault> {
        self.room_video
            .install_door_tiles(self.content.rooms.world.enemy_sheets(), self.display)
    }
}

impl super::State {
    fn finish_shaft_background(
        &mut self,
        tiles: &mut PassageTiles<'_>,
        work: super::ShaftBackground,
    ) -> Result<(), Fault> {
        if self.passage.room.entry.view.is_affine() {
            self.advance_room_tiles(tiles, work)?;
        }
        Ok(())
    }

    fn advance_room_tiles(
        &mut self,
        tiles: &mut PassageTiles<'_>,
        work: super::ShaftBackground,
    ) -> Result<(), Fault> {
        let mut background = self.room_tiles;
        background.advance(work);
        if background != self.room_tiles {
            tiles.background(background)?;
            self.room_tiles = background;
        }
        Ok(())
    }

    pub(super) fn finish_passage(&mut self, doors: Doors, report: &rooms::doors::Report) {
        self.passage.finish(doors, report);
    }

    pub fn load_seeded(
        &mut self,
        through: types::DoorwayId,
        seeded: Seeded<'_>,
    ) -> Result<(), Fault> {
        let Seeded {
            room_video,
            clock,
            progress,
            content,
            rules,
        } = seeded;
        let visit = Visit {
            rules,
            content,
            progress,
            carry: LoadCarry {
                palettes: self.palette.clone(),
                random: clock.random,
            },
        };
        let ready = self.next_room(through, &visit)?;
        ready.drawn_at_seed()?;
        let InstalledPassage { taken, palette, .. } = self.passage.install(
            ready,
            &mut PassageTiles {
                room_video,
                content,
                display: super::RoomDisplay::Encode,
            },
        )?;
        self.seat_seeded(taken, content, rules);
        self.palette = palette;
        Ok(())
    }

    fn seat_seeded(&mut self, taken: Taken, content: &Content, rules: &Rules) {
        let mut enemies = super::station::Enemies::none(self.quake);
        self.quake = self.passage_quake(
            super::QuakeTurn {
                quake: enemies.quake,
                loaded: None,
                ridley: taken.placed.ridley.as_ref(),
            },
            content,
            rules,
        );
        self.station.passed(&mut enemies, Some(taken));
    }

    pub(super) fn publish_passage(
        &mut self,
        handoff: PassageHandoff<'_>,
        ready: Option<PassageArrival>,
    ) -> Result<Option<Taken>, Fault> {
        let PassageHandoff {
            room_video,
            video,
            content,
            owners,
            ..
        } = handoff;
        let mut tiles = PassageTiles {
            room_video,
            content,
            display: video.display,
        };
        let taken = ready
            .map(|current| self.take_passage(current, &mut tiles, owners))
            .transpose()?;
        if taken.is_none() {
            self.finish_shaft_background(&mut tiles, video.shaft_background)?;
        }
        if video.enemy_tiles == EnemyTileTransfer::Published {
            tiles.door_tiles()?;
        }
        Ok(taken)
    }

    pub(super) fn load_passage(
        &self,
        turn: &mut super::PassageTurn,
        work: &super::frame::RoomTurnFrame<'_>,
    ) -> Result<Option<PassageArrival>, Fault> {
        play::passage_load_handoff(turn.exports.room_load(), |doorway| {
            let mut ready = self.next_room(
                doorway,
                &Visit {
                    rules: work.rules,
                    content: work.content,
                    progress: work.progress,
                    carry: LoadCarry {
                        palettes: turn.owners.palette.clone(),
                        random: turn.owners.random,
                    },
                },
            )?;
            Ok(play::LoadedPassageRoom {
                completion: ready.loaded.arrival.completion.take(),
                output: ready,
            })
        })
        .map_err(|refusal| refusal.fold(std::convert::identity, Fault::RoomLoadCompletion))
    }

    fn take_passage(
        &mut self,
        current: PassageArrival,
        tiles: &mut PassageTiles<'_>,
        owners: &mut super::station::OwnerInputs,
    ) -> Result<Taken, Fault> {
        let InstalledPassage {
            taken,
            palette: colours,
            random: sequence,
        } = self.passage.install(current, tiles)?;
        owners.carry(colours, sequence);
        tiles.tileset(taken.uploads)?;
        self.passage.room.uploaded(taken.uploads);
        Ok(taken)
    }

    fn next_room(
        &self,
        through: types::DoorwayId,
        visit: &Visit<'_>,
    ) -> Result<PassageArrival, Fault> {
        let here = &self.passage.room;
        let ready = visit.load(
            RoomLoad::Passage {
                doorway: through,
                work_starts: rooms::doors::Phase::POPULATION_WORK_STARTS,
            },
            Leaving {
                screens: Some(&here.blocks.screens),
                view: here.entry.view,
            },
            self.station.stage,
        )?;
        let version = room_loading::version(&visit.content.rooms.world, ready.arrival.destination)
            .ok_or(Fault::Load(LoadFault::Room(through)))?;
        Ok(PassageArrival {
            loaded: ready.carried_into(here).map_err(Fault::Load)?,
            enemy_tiles: version.door_enemy_tiles.clone(),
        })
    }
}

impl super::station::OwnerInputs {
    const fn carry(&mut self, palette: Palettes, random: shared_random::RandomSequence) {
        self.palette = palette;
        self.random = random;
    }
}

struct InstalledPassage {
    taken: Taken,
    palette: Palettes,
    random: shared_random::RandomSequence,
}

pub(super) struct PassageArrival {
    loaded: LoadedRoom,
    enemy_tiles: Vec<data::assets::actors::DoorEnemyTiles>,
}

impl PassageArrival {
    pub(super) const fn room(&self) -> &Room {
        &self.loaded.room
    }

    const fn drawn_at_seed(&self) -> Result<(), Fault> {
        if matches!(self.loaded.arrival.completion.as_ref(), Some(reply) if reply.pending_draws != 0)
        {
            Err(Fault::SeedDraws)
        } else {
            Ok(())
        }
    }
}

impl State {
    fn install(
        &mut self,
        ready: PassageArrival,
        tiles: &mut PassageTiles<'_>,
    ) -> Result<InstalledPassage, Fault> {
        let loaded = ready.loaded;
        let placed = loaded.placing;
        let shaft = placed
            .actors
            .overlay()
            .map(|_| super::shaft::EscapeShaft::place(&loaded.room.entry.view))
            .transpose()?;
        if placed.shaft_placement.is_some() {
            tiles.overlay()?;
        }
        tiles.room_video.room_loaded(ready.enemy_tiles);
        self.room = loaded.room;
        self.map_room = loaded.map;
        let taken = Taken {
            warning_wait: loaded.warning_wait,
            placed,
            shaft,
            uploads: loaded.arrival.tileset,
        };
        Ok(InstalledPassage {
            taken,
            palette: loaded.arrival.palettes,
            random: loaded.arrival.random,
        })
    }
}

pub struct LoadedRoom {
    pub(super) warning_wait: Option<actors::population::encounter::WarningWait>,
    pub room: Room,
    pub(super) map: hud::Room,
    pub(super) arrival: rooms::loader::RoomArrival,
    pub(super) placing: PopulationPlacement,
}

impl LoadedRoom {
    fn carried_into(self, before: &Room) -> Result<Self, LoadFault> {
        let Self { room, .. } = self;
        let Room {
            entry: original_entry,
            ..
        } = room;
        let mut entry = shaft_entry::State {
            displayed: before.entry.displayed,
            ..original_entry
        };
        entry.fetched()?;
        entry.show_affine();
        Ok(Self {
            room: Room {
                entry,
                tileset: before.tileset,
                ..room
            },
            ..self
        })
    }
}

#[derive(Clone, Copy, Default)]
pub struct Leaving<'a> {
    pub screens: Option<&'a tilemap::Screens>,
    pub view: shaft_entry::View,
}

pub(super) struct Visit<'a> {
    pub(super) rules: &'a Rules,
    pub(super) content: &'a Content,
    pub(super) progress: &'a Progress,
    pub(super) carry: LoadCarry,
}

impl Visit<'_> {
    pub(super) fn load(
        &self,
        request: RoomLoad,
        leaving: Leaving<'_>,
        stage: Stage,
    ) -> Result<LoadedRoom, Fault> {
        let loaded = load(
            LoadSource {
                world: &self.content.rooms.world,
                turn: LoadTurn {
                    load: request,
                    content: &self.content.loader,
                    run: self.progress,
                },
            },
            leaving,
            &self.carry,
            Placing {
                ceres_colours: &self.content.ceres_colours,
                door_program: &self.content.door_program,
                warning: self.rules.encounter.warning()?,
                stage,
            },
        )?;
        let warning_wait = self.content.begin_encounter(
            loaded.room.destination(),
            self.rules,
            &loaded.placing.actors,
        )?;
        Ok(LoadedRoom {
            warning_wait,
            ..loaded
        })
    }
}

#[derive(Clone, Copy)]
pub struct Placing<'a> {
    pub warning: actors::warning::WarningRules,
    pub ceres_colours: &'a actors::population::placing::PopulationColourSets,
    pub door_program: &'a actors::door::DoorProgram,
    pub stage: Stage,
}

pub struct LoadSource<'a> {
    pub world: &'a data::assets::world::World,
    pub turn: LoadTurn<'a>,
}

pub fn load(
    source: LoadSource<'_>,
    leaving: Leaving<'_>,
    carry: &LoadCarry,
    placing: Placing<'_>,
) -> Result<LoadedRoom, Fault> {
    let LoadSource { world, turn } = source;
    let target =
        crate::content::loader::passage_target(world, turn.load).map_err(Fault::RoomLoad)?;
    let Placing {
        ceres_colours,
        door_program,
        stage,
        warning,
    } = placing;
    let station = warning.progress(stage, &turn.run.defeated);
    let rooms::loader::ResolvedRoom { parts, placed } = turn
        .resolve(
            carry,
            rooms::ceres_setup::haze_colour(station.ridley),
            |population| answer_population(population, station, ceres_colours, door_program),
        )
        .map_err(Fault::RoomLoad)?
        .ok_or(Fault::NewGame)?;
    let built = play::RoomEntry::build(parts, leaving.screens, leaving.view.room);
    admit_blocks(&built.blocks, &built.content)?;
    loaded_room(built, leaving.view, placed, target)
}

fn loaded_room(
    built: play::RoomEntry,
    before: shaft_entry::View,
    placing: PopulationPlacement,
    target: Option<types::DoorwayId>,
) -> Result<LoadedRoom, Fault> {
    let arrival = built.arrival;
    let view = shaft_entry::View {
        room: built.view,
        ..before
    };
    let entry = shaft_entry::State::loaded(view, built.slopes, built.setup, arrival.haze)
        .map_err(Fault::Load)?;
    Ok(LoadedRoom {
        warning_wait: None,
        room: Room {
            id: arrival.destination.room,
            version: arrival.destination.version,
            area: built.area,
            entered_through: target,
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

pub(crate) fn admit_blocks(
    blocks: &tilemap::State,
    content: &tilemap::RoomContent,
) -> Result<(), Fault> {
    let extent = data::room::Screens {
        width: blocks.screens.size.across(),
        height: blocks.screens.size.down(),
    };
    if u16::from(blocks.cells.width()) != extent.blocks_across()
        || blocks.cells.cells().len() != extent.blocks()
    {
        Err(Fault::CameraTurn)
    } else {
        blocks
            .admit_scroll(content)
            .map_err(tilemap::ScrollRefusal::Unsupported)
            .map_err(Fault::Blocks)
    }
}

pub struct Seeded<'a> {
    pub room_video: &'a mut RoomVideo,
    pub clock: super::frame::State,
    pub progress: &'a Progress,
    pub content: &'a Content,
    pub rules: &'a Rules,
}

pub(super) struct Taken {
    pub(super) warning_wait: Option<actors::population::encounter::WarningWait>,
    pub(super) placed: PopulationPlacement,
    pub(super) shaft: Option<super::shaft::EscapeShaft>,
    uploads: TilesetId,
}

pub(super) fn scene(
    samus: &player::movement::Samus,
    camera: &camera::Camera,
    palette: &Palettes,
) -> Scene {
    Scene {
        samus: samus.position,
        seen: Pair {
            x: camera.seen().x.pixel(),
            y: camera.seen().y.pixel(),
        },
        camera: camera.position(),
        palettes: palette.clone(),
    }
}

#[derive(Clone, Copy)]
pub(super) struct DoorsTurn<'a> {
    passing: &'a Passing,
    play: FrameOfPlay<'a>,
    timer_running: PassageTimer,
    room_music: &'a RoomMusic,
    content: &'a Content,
}

const fn doors_inputs(turn: DoorsTurn<'_>) -> rooms::doors::Inputs<'_> {
    let DoorsTurn {
        passing,
        play,
        timer_running,
        room_music,
        content,
    } = turn;
    rooms::doors::Inputs {
        play,
        turn_ready: passing.timing.work_done,
        contents: passing.admitted.contents,
        publishes: passing.timing.publishes,
        sounds_sent: passing.admitted.audio.sounds_sent,
        timer_running,
        doorway: None,
        escape: rooms::doors::EscapeContext::NoEscape,
        groups: content.colour_groups.groups,
        music_reply: &passing.admitted.audio.music,
        room_music,
    }
}

pub(super) const OUT_OF_PLAY: FrameOfPlay = FrameOfPlay {
    reached: &[],
    door_cells: &[],
    here_dark: rooms::doors::ItemVisibility::Visible,
};
