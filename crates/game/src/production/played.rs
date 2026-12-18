use self::room_video::RoomVideo;
use player::movement::JumpButton;
use session::progress::Progress;
pub mod arrival;
mod camera;
mod ceres_doors;
pub mod clock_picture;
pub mod departure;
pub mod discovery;
pub mod explosion;
pub mod flashback;
pub mod flight;
pub mod frame;
pub mod front_end;
mod health;
pub(in crate::production) mod hud;
pub mod intro;
pub mod intro_missiles;
pub mod intro_rooms;
pub mod landing_site;
pub mod passage;
pub mod quake;
mod ridley;
mod ridley_picture;
mod ridley_ribs;
mod room_bg1;
mod room_palette;
pub mod room_tiles;
pub mod room_video;
pub mod samus;
pub(crate) mod samus_picture;
pub mod save_snapshot;
pub mod shaft;
pub mod shaft_sound;
mod start;
pub mod station;
pub mod warning;
pub mod warning_drawing;
pub mod zebes;

pub use crate::content::{ImportFault, RoomIntake};
pub use crate::exact::encode::display::{FrontScrollSink, RoomDisplay};
pub use crate::exact::encode::sprites::RidleyBodySink;
pub use crate::production::systems::shaft_picture::ShaftPictureSink;
pub use hud::{HudFrame, UnproducedInput};
pub use start::{NewGameBegins, StartContent};

#[derive(Clone, Copy, Debug)]
pub struct PictureSinks {
    pub display: RoomDisplay,
    pub shaft: ShaftPictureSink,
    pub front_scroll: FrontScrollSink,
    pub ridley_body: RidleyBodySink,
}

impl PictureSinks {
    pub const ENCODE: Self = Self {
        display: RoomDisplay::Encode,
        shaft: ShaftPictureSink::Encode,
        front_scroll: FrontScrollSink::Encode,
        ridley_body: RidleyBodySink::Encode,
    };
}

use crate::production::animation::AppearanceContent;
use crate::production::content::MovementContent;
use crate::production::room_loading::{LoadFault, Rooms};
use crate::production::shaft::LightsFault;
use ::hud::{FrameOutputs, HerMap, HudPictures};
use actors::ceres::{ElevatorLock, RidleyContent, RidleyPlacing};
use flow::modes::{HandOn, Mode};
use passage::{Admitted, Passing, Timing};
use player::PlayerReport;
use player::appearance::Figure;
use player::health::PlayedFrame;
use player::pose::Pose;
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{Activity, ColourGroup, Exports};
use serde::{Deserialize, Serialize};
use station::Report as StationReport;
use types::{Buttons, Item, Parity, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraFrame {
    #[serde(rename = "time_stopped")]
    pub time: ::camera::CameraTime,
    pub lead_set: Option<::camera::LeadSetting>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs {
    pub held: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    pub parity: Parity,
    pub energy: types::WholeEnergy,
    pub liquid: player::appearance::Liquid,
    pub sounds_waiting: player::appearance::SoundsWaiting,
    pub activities: Set<player::appearance::Activity>,
    pub charge: player::appearance::Charge,
    pub suit: player::appearance::Suit,
    pub grapple: player::appearance::GrappleActivity,
    pub geometry: crate::production::world::MovementWorld,
    pub camera_frame: CameraFrame,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Content {
    pub cartridge_format: crate::exact::save_files::Format,
    pub clock_figures: data::assets::countdown::Figures,
    pub standing: Option<crate::samus_appearance_bridge::elevator::Art>,
    #[serde(serialize_with = "serialize_track")]
    pub shaft_track: Option<shaft::Track>,
    pub graphics: Option<std::sync::Arc<data::assets::RoomGraphics>>,
    pub wall_jump_dust_art: Option<data::assets::samus::WallJumpDustArt>,
    pub shaft_vent_art: Option<data::assets::shaft::VentPictures>,
    pub shaft_burst_art: Option<shaft::BurstArt>,
    pub movement: MovementContent,
    pub appearance: AppearanceContent,
    pub samus_body_art: Option<crate::samus_appearance_bridge::body::BodyArt>,
    #[serde(with = "serde_big_array::BigArray")]
    pub colour_groups: [ColourGroup; PALETTE_SLOTS],
    #[serde(serialize_with = "serialize_rooms")]
    pub rooms: Rooms,
    pub loader: rooms::loader::LoaderContent,
    pub owner_sets: render::OwnerSets,
    pub ceres_colours: actors::ceres::PopulationColourSets,
    pub hud: HudPictures,
    pub opening_hud: Option<(::hud::OpeningFrame, ::hud::OpeningPreview)>,
    pub map: HerMap,
    pub start: scenes::arrival::Start,
    pub ridley: RidleyContent,
    pub ridley_ribs_art: Option<data::assets::ridley_ribs::Art>,
    pub warning: Option<warning::Content>,
    pub ridley_picture: Option<data::assets::ridley_picture::Art>,
}

fn serialize_rooms<S: serde::Serializer>(rooms: &Rooms, serializer: S) -> Result<S::Ok, S::Error> {
    (&rooms.world, &rooms.tilesets, &rooms.actors.beacon).serialize(serializer)
}

fn serialize_track<S: serde::Serializer>(
    track: impl core::borrow::Borrow<Option<shaft::Track>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    track
        .borrow()
        .as_ref()
        .map(<[_; data::assets::shaft::ROTATION_SAMPLES]>::as_slice)
        .serialize(serializer)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rules {
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
    pub camera: ::camera::Rules,
    pub doors: rooms::doors::Rules,
    pub health: player::health::HealthRules,
    pub hud: ::hud::Rules,
    pub ceres: actors::ceres::Rules,
    pub arrival: scenes::arrival::Rules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub blackout: Option<super::blackout::LiveRoom>,
    pub play_time: types::PlayTime,
    #[serde(rename = "clock_picture")]
    pub saved_clock_picture: clock_picture::ClockPicture,
    pub room_tiles: room_tiles::ShaftBackground,
    pub samus: player::State,
    pub camera: ::camera::Camera,
    pub exposure: ::camera::ExposureState,
    pub health: player::health::State,
    pub hud: ::hud::HudState,
    pub passage: passage::State,
    pub shaft_sound: sound::RumbleSender,
    pub palette: Palettes,
    pub station: station::State,
    pub quake: effects::quake::State,
    pub arrival: arrival::State,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outputs {
    pub cartridge_work: Option<(::save_files::FrameOfWork, ::save_files::SaveWork)>,
    pub serviced_vram: Vec<crate::state::video::VramTransfer>,
    pub movement: Option<player::movement::Outcome>,
    pub samus_body: Option<core::ops::Range<usize>>,
    pub sounds: Vec<player::appearance::SoundOffer>,
    pub contact: Option<player::appearance::GraphicalContact>,
    pub doors: rooms::doors::Report,
    pub health: Option<PlayedFrame>,
    pub hud: Option<FrameOutputs>,
    pub early_map_position: Option<types::Position>,
    pub opening_hud: Option<::hud::UpperRow>,
    pub station: station::Report,
    pub blackout_handoff: Option<HandOn<ElevatorLock>>,
    pub next_mode: Option<Mode>,
    pub quake: Option<effects::quake::Effects>,
}

impl Outputs {
    const fn quiet(doors: rooms::doors::Report) -> Self {
        Self {
            cartridge_work: None,
            serviced_vram: Vec::new(),
            movement: None,
            samus_body: None,
            sounds: Vec::new(),
            contact: None,
            doors,
            health: None,
            hud: None,
            early_map_position: None,
            opening_hud: None,
            station: station::Report::quiet(),
            blackout_handoff: None,
            next_mode: None,
            quake: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Pose(Pose),
    Body(Pose),
    Clip(Figure),
    CameraRoom,
    CameraTurn,
    ProgressTurn,
    Geometry,
    Refused(player::movement::Refused<tilemap::MotionRefusal>),
    Load(LoadFault),
    RoomLoad(rooms::RoomLoadRefusal),
    RoomLoadCompletion(rooms::doors::RoomLoadCompletionRefusal),
    Suit,
    NewArea,
    Hud,
    HudInput(UnproducedInput),
    HudStartup,
    ArrivalNews,
    ArrivalHandoff,
    Cartridge(crate::production::save_files::Fault),
    CartridgeReceipt,
    Actor(station::ActorFault),
    ArrivalGraphics,
    DoorEnemyGraphics,
    NewGame,
    Escape,
    VideoMemory,
    StandingPicture(super::blackout::Fault),
    Quake,
    Lights(LightsFault),
    SamusBody(Figure),
    WallJumpDustArt,
    SamusTiles(Figure),
    Sprites(crate::production::sprite_budget::Refusal),
    FamiliesDrawAtSeed,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub inputs: &'a Inputs,
    pub passing: &'a Passing,
    pub hud: &'a HudFrame,
}

struct Work<'a> {
    passing: &'a Passing,
    timer: rooms::doors::PassageTimer,
    content: &'a Content,
    rules: &'a Rules,
}

struct OrdinaryCandidates {
    player: samus::RoomTurn,
    enemies: station::Enemies,
    health: PlayedFrame,
    inputs: station::OwnerInputs,
}

struct PassageCandidates {
    exports: Exports,
    enemies: station::Enemies,
    inputs: station::OwnerInputs,
}

impl State {
    pub fn step(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        frame: Frame<'_>,
        (content, rules): (&Content, &Rules),
    ) -> Result<Outputs, Fault> {
        self.step_with_shaft_picture_sink(
            (room_video, clock, progress),
            frame,
            (content, rules, ShaftPictureSink::Encode),
        )
    }

    pub fn step_with_shaft_picture_sink(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        frame: Frame<'_>,
        (content, rules, shaft_picture): (&Content, &Rules, ShaftPictureSink),
    ) -> Result<Outputs, Fault> {
        self.step_with_picture_sinks(
            (room_video, clock, progress),
            frame,
            (
                content,
                rules,
                PictureSinks {
                    display: RoomDisplay::Encode,
                    shaft: shaft_picture,
                    front_scroll: FrontScrollSink::Encode,
                    ridley_body: RidleyBodySink::Encode,
                },
            ),
        )
    }

    pub fn step_with_picture_sinks(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        frame: Frame<'_>,
        (content, rules, sinks): (&Content, &Rules, PictureSinks),
    ) -> Result<Outputs, Fault> {
        let passing = frame.passing;
        let turn = play::RoomTurn::of(self.arrival.preparing().into(), &self.passage.doors);
        let mut output = turn.run(frame::RoomWork {
            state: self,
            owners: (&mut *room_video, clock, progress),
            frame,
            admitted: (content, rules, sinks),
        })?;
        sinks.display.receive((), || {
            warning_drawing::publish(&mut room_video.video, output.station.warning.as_ref())?;
            self.prepare_affine(room_video);
            Ok(())
        })?;
        if passing.timing.publishes() {
            sinks
                .display
                .stage(|| Self::publish_sprites(room_video, content));
            output.serviced_vram =
                room_video.publish_room(content.standing.as_ref(), sinks.display)?;
        }
        Ok(output)
    }

    fn prepare_affine(&self, room_video: &mut RoomVideo) {
        let entry = &self.passage.room.entry;
        if !entry.view.affine() {
            return;
        }
        crate::exact::encode::plane::room_affine(
            &mut room_video.video,
            entry.view.transform(),
            entry.displayed,
        );
    }

    fn publish_sprites(room_video: &mut RoomVideo, content: &Content) {
        room_video.publish_sprites();
        let Some(art) = &content.samus_body_art else {
            return;
        };
        art.publish_tiles(&mut room_video.video);
        room_video.video.batch.samus_tiles = crate::state::video::SamusTileUploads::default();
    }

    fn play(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        turn: Frame<'_>,
        (content, rules, sinks): (&Content, &Rules, PictureSinks),
    ) -> Result<Outputs, Fault> {
        let inputs = turn.inputs;
        let Passing { timing, admitted } = turn.passing;
        let room = self.ordinary_room(inputs)?;
        let candidates = self.play_actors_and_samus((turn, *clock, progress), (content, rules))?;
        let (player, mut enemies, health) =
            (candidates.player, candidates.enemies, candidates.health);
        let (random, mut palette) = (candidates.inputs.random, candidates.inputs.palette);
        let mut her = player.report;
        let uploads = samus::tiles(&her, content)?;
        samus_picture::publish_suit_colours(&her, &content.owner_sets, &mut palette)?;
        let mut samus = her.samus;
        let pad_and_cover = self.station.pad(&mut samus, rules);
        let camera =
            self.follow_room_player(player.camera, &samus, (&room, inputs.camera_frame, rules))?;
        let (body, shaft_picture) = self.play_body_picture(
            (&her, health, camera.position()),
            (&enemies, *timing),
            (inputs, content),
        )?;
        let (hud_state, hud_outputs) = self.hud_frame(
            (*clock, progress),
            (
                &warning::countdown_input(turn.hud, enemies.warning.as_ref())?,
                hud::PostMoveHud {
                    pose: samus.pose,
                    position_before_pose_fit: player.early_map_position,
                    energy: health.state.energy.whole,
                },
            ),
            (content, rules),
        )?;
        let clock_picture =
            room_video.draw_clock(content, hud_outputs.countdown.picture, *timing)?;
        let mut quake = ridley::flyby_effects(&enemies, &mut samus, content, &mut palette)?;
        let reach =
            self.late_shaft_turn(&mut enemies, (&mut her, &mut samus), (inputs, content))?;
        let draw_shake = effects::quake::drawn_offset(quake, effects::quake::Time::Running);
        let shaken = quake::update(&mut quake)?;
        let doors = self.export_played_doors(
            (turn.passing, content, rules),
            (&her, &hud_state),
            (&samus, &camera, &palette),
        )?;

        let picture = shaft::composition::PictureFrame {
            view: camera.position(),
            shake: draw_shake,
            refresh: shaken.actor_shake,
            timer: hud_outputs.countdown.picture,
            body,
            held_body: None,
            samus_turn: Some(&mut her),
        };
        let sprites = self.assemble_play_picture(
            (room_video, sinks),
            (&mut enemies, content),
            (&hud_state, shaft_picture, picture),
        )?;
        let (doors, room, report) = doors.into_parts();
        let shaft_offer = self.shaft_outputs(enemies.shaft_actors, &report, admitted)?;

        self.prepare_play_tiles(room_video, uploads, (content, &camera, shaken.front, sinks));

        self.samus.played(samus, &her, JumpButton::of(inputs.held));
        self.station.pad_and_cover = pad_and_cover;
        self.camera = camera;
        self.passage.doors = doors;
        self.palette = room.palettes;
        sinks
            .display
            .stage(|| self.prepare_room_palette(room_video, *timing));
        self.health = health.state;
        self.record_warning_progress(progress, enemies.warning.as_ref())?;
        self.hud = hud_state;
        room_video.clock_picture = clock_picture;
        self.finish_room_actors(
            (room_video, sinks.display),
            &mut enemies,
            (*timing, quake, shaken),
        );
        self.finish_room_frame(clock, (report.finishing, *timing), random);
        let arrival_mode = self.after_play(
            (room_video, *timing, sinks.display),
            progress,
            (content, rules),
        )?;
        let blackout_handoff = super::scene_mode::rooms_handoff(reach);
        Ok(Outputs {
            movement: her.outcome,
            samus_body: sprites.samus,
            sounds: her.sounds,
            contact: her.contact,
            health: Some(health),
            hud: Some(hud_outputs),
            early_map_position: Some(player.early_map_position),
            station: StationReport::played(enemies, sprites.door, shaft_offer),
            next_mode: arrival_mode
                .or_else(|| blackout_handoff.as_ref().map(|handoff| handoff.owner)),
            blackout_handoff,
            quake: Some(shaken),
            ..Outputs::quiet(report)
        })
    }

    fn export_played_doors(
        &self,
        (passing, content, rules): (&Passing, &Content, &Rules),
        (her, hud_state): (&PlayerReport, &::hud::HudState),
        (samus, camera, palette): (&player::movement::Samus, &::camera::Camera, &Palettes),
    ) -> Result<Exports, Fault> {
        let work = Work {
            passing,
            timer: hud::countdown_begun(hud_state),
            content,
            rules,
        };
        self.passage
            .in_play(her, passage::scene(samus, camera, palette), &work)
    }

    fn follow_room_player(
        &self,
        player: Option<::camera::Samus>,
        samus: &player::movement::Samus,
        (room, input, rules): (&::camera::Room, CameraFrame, &Rules),
    ) -> Result<::camera::Camera, Fault> {
        let held = super::camera_semantic::subject(samus, None);
        let subject = player.unwrap_or(held);
        let frame = super::camera_semantic::frame(subject, room, input);
        camera::follow(self.camera, &rules.camera, &frame)
    }

    fn queue_ridley_ribs(
        room_video: &mut RoomVideo,
        enemies: &station::Enemies,
        content: &Content,
    ) -> Result<(), Fault> {
        ridley_ribs::queue(
            &mut room_video.video.batch,
            enemies.ridley.as_ref(),
            content.ridley_ribs_art.as_ref(),
        )
    }

    fn prepare_play_tiles(
        &mut self,
        room_video: &mut RoomVideo,
        uploads: Option<crate::state::video::SamusTileUploads>,
        (content, camera, shake, sinks): (
            &Content,
            &::camera::Camera,
            effects::quake::Offset,
            PictureSinks,
        ),
    ) {
        if let Some(uploads) = uploads {
            room_video.video.batch.samus_tiles = uploads;
        }
        self.prepare_play_picture(
            room_video,
            content,
            (::camera::ViewPosition(camera.position()), shake, sinks),
        );
    }

    fn finish_room_actors(
        &mut self,
        (room_video, display): (&mut RoomVideo, RoomDisplay),
        enemies: &mut station::Enemies,
        (timing, quake, shaken): (Timing, effects::quake::State, effects::quake::Effects),
    ) {
        if let Some(shaft) = &enemies.shaft {
            shaft.update_entry(&mut self.passage.room.entry, timing);
        }
        self.station.ran(enemies);
        display.stage(|| {
            self.prepare_ordinary_back_scroll(room_video, Some(shaken), timing.publishes);
        });
        self.quake = quake;
    }

    fn finish_room_frame(
        &mut self,
        clock: &mut frame::State,
        (finishing, timing): (rooms::doors::Finishing, Timing),
        random: shared_random::RandomSequence,
    ) {
        let shaft_publication = self.station.escape_shaft.as_ref().map(|_| timing.publishes);
        *clock = clock.after(finishing.after_shaft_publication(shaft_publication), random);
        self.play_time = session::play_time::after_work(
            self.play_time,
            self.health.energy.whole,
            timing.work_begun,
        );
    }

    const fn elevator_lock(&self) -> actors::ceres::picture::ElevatorAtStart {
        let Some(shaft) = &self.station.escape_shaft else {
            return actors::ceres::picture::ElevatorAtStart::Unlocked;
        };
        shaft.locked
    }

    const fn elevator_locked(&self) -> bool {
        self.elevator_lock().is_locked()
    }

    fn play_actors_and_samus(
        &self,
        (
            Frame {
                inputs, passing, ..
            },
            clock,
            progress,
        ): (Frame<'_>, frame::State, &Progress),
        (content, rules): (&Content, &Rules),
    ) -> Result<OrdinaryCandidates, Fault> {
        let locked = self.elevator_locked();
        let player = if locked || self.station.pad_and_cover.holds_her() {
            play::ScheduledTurn::Held
        } else {
            play::ScheduledTurn::Admitted(samus::MovingPlayer {
                state: self,
                inputs,
                content,
                rules,
            })
        };
        let turn = play::RunningCut {
            population: play::ScheduledTurn::Admitted(station::Population {
                state: self,
                timing: passing.timing,
                clock,
                progress,
                content,
                rules,
            }),
            player,
            start: self.samus.movement.position,
            contact_geometry: (!locked).into(),
        }
        .run(station::OwnerInputs {
            random: clock.drawn(passing.timing, passing.admitted.random),
            palette: self.palette.clone(),
        })
        .map_err(|refusal| match refusal {
            play::RunningRefusal::Population(fault) | play::RunningRefusal::Player(fault) => fault,
        })?;
        let enemies = station::Enemies::from_turn(turn.population, self.quake);
        let held = samus::RoomTurn::held(&self.samus);
        let player = turn.player.unwrap_or(held);
        let health = self.health_frame(turn.encounter.hit, rules);
        Ok(OrdinaryCandidates {
            player,
            enemies,
            health,
            inputs: turn.inputs,
        })
    }

    fn late_shaft_turn(
        &self,
        enemies: &mut station::Enemies,
        (her, samus): (&mut PlayerReport, &mut player::movement::Samus),
        (inputs, content): (&Inputs, &Content),
    ) -> Result<Option<actors::ceres::ElevatorLock>, Fault> {
        let Some(shaft) = &mut enemies.shaft else {
            return Ok(None);
        };
        let track = content.shaft_track.as_ref().ok_or(Fault::Escape)?;
        let start = enemies.shaft_actors.and_then(|turn| turn.start_rotation);
        let reach = play::LateRoomReach {
            current: *samus,
            carried_pose: self.samus.movement.choices.latest,
        };
        let mut owner = shaft::LateReach {
            shaft,
            start,
            track,
        };
        let Some(lock) = reach.reach(&mut owner)? else {
            return Ok(None);
        };
        let clip = match lock.animation {
            actors::ceres::ElevatorAnimation::StartStanding => {
                player::appearance::StandingClip::Starts {
                    start_slowdown: inputs.liquid.start_slowdown,
                }
            }
            actors::ceres::ElevatorAnimation::Preserve => player::appearance::StandingClip::Keeps,
        };
        let reach = player::appearance::ElevatorReach {
            side: lock.standing,
            clip,
        };
        her.reach_elevator(samus, reach, &content.appearance)
            .map_err(|player::appearance::MissingClip(figure)| Fault::Clip(figure))?;
        Ok(Some(lock))
    }

    fn ordinary_room(&self, inputs: &Inputs) -> Result<::camera::Room, Fault> {
        if inputs.items[Item::VariaSuit] || inputs.items[Item::GravitySuit] {
            return Err(Fault::Suit);
        }
        Ok(self.passage.room.camera.clone())
    }

    fn pass(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        Frame {
            inputs, passing, ..
        }: Frame<'_>,
        (content, rules, sinks): (&Content, &Rules, PictureSinks),
    ) -> Result<Outputs, Fault> {
        let PassageCandidates {
            mut exports,
            mut enemies,
            inputs:
                station::OwnerInputs {
                    mut random,
                    mut palette,
                },
        } = self.passage_population(passing, (*clock, progress), (content, rules))?;
        let her = exports.scene.her;
        let view = exports.scene.camera;
        let mut drawn = self.samus.clone();
        drawn.movement.position = her;
        let jump_visit = play::passage_jump_history(
            &self.passage.doors,
            passing.timing.work_begun,
            &exports.report,
        );
        passage::write_jump_history(&mut drawn, jump_visit, JumpButton::of(inputs.held));
        let pad_and_cover = self.passage_pad(&mut drawn.movement, &exports.report, rules);
        let out_of_play = hud::out_of_play(&exports.report);
        let countdown = self.hud.countdown.passage_picture(out_of_play.doors_draw);
        let clock_picture = room_video.draw_clock(content, countdown, passing.timing)?;
        self.prepare_passage_shaft_picture(
            (room_video, sinks.shaft),
            (&mut enemies, content),
            (view, drawn.movement, inputs),
        )?;
        let shaft_sound_offer =
            self.shaft_outputs(enemies.shaft_actors, &exports.report, &passing.admitted)?;
        self.station.pad_and_cover = pad_and_cover;
        self.samus.movement = drawn.movement;
        self.samus.last_draw_jump = drawn.last_draw_jump;
        self.apply_passage_view(room_video, content, (&exports, passing.timing, sinks));
        let taken = self.load_passage_room(
            (room_video, progress),
            exports.room_load(),
            (content, (&mut palette, &mut random)),
        )?;
        self.passage_video(
            room_video,
            (taken.as_ref(), &passing.admitted),
            (content, sinks.display),
        )?;
        Self::queue_ridley_ribs(room_video, &enemies, content)?;
        let ridley_placed = taken
            .as_ref()
            .and_then(|taken| taken.placed.as_ref())
            .and_then(|placed| placed.ridley.clone());
        self.quake = self.passage_quake(
            enemies.quake,
            (taken.as_ref(), ridley_placed.as_ref()),
            (content, rules),
        );
        let shaft_overlay_placement = taken
            .as_ref()
            .and_then(|taken| taken.shaft_placement)
            .map(|placement| placement.upload);
        self.station.passed(&mut enemies, taken);
        let (doors, _, report) = exports.into_parts();
        self.camera = self
            .camera
            .change_lead(::camera::LeadChanges::after_passage(
                report.load,
                inputs.camera_frame.lead_set,
            ));
        self.palette = palette;
        sinks
            .display
            .stage(|| self.prepare_room_palette(room_video, passing.timing));
        *clock = clock.after(report.finishing, random);
        room_video.clock_picture = clock_picture;
        self.hud.out_of_play(&out_of_play);
        self.finish_passage(doors, &report);
        Ok(Outputs {
            station: station::Report {
                shaft_overlay_placement,
                shaft_sound_offer,
                ridley_placed,
                ..station::Report::from_enemies(enemies)
            },
            ..Outputs::quiet(report)
        })
    }
    fn shaft_outputs(
        &mut self,
        turn: Option<actors::ceres::OverlayTurn>,
        doors: &rooms::doors::Report,
        admitted: &Admitted,
    ) -> Result<Option<sound::Offer>, Fault> {
        shaft_sound::turn(
            &mut self.shaft_sound,
            turn,
            doors,
            admitted.audio.shaft_reply,
        )
    }

    fn passage_population(
        &self,
        passing: &Passing,
        (clock, progress): (frame::State, &Progress),
        (content, rules): (&Content, &Rules),
    ) -> Result<PassageCandidates, Fault> {
        let turn = play::PassageCut {
            doors: &self.passage.doors,
            work: passing.timing.work_begun,
            fade: passing.timing.work_done,
            start: self.samus.movement.position,
            population: station::Population {
                state: self,
                timing: passing.timing,
                clock,
                progress,
                content,
                rules,
            },
            export: passage::ExportTurn {
                state: self,
                passing,
                content,
                rules,
            },
        }
        .run(station::OwnerInputs {
            random: clock.drawn(passing.timing, passing.admitted.random),
            palette: self.palette.clone(),
        })
        .map_err(|refusal| match refusal {
            play::PassageRefusal::Population(fault) | play::PassageRefusal::Export(fault) => fault,
        })?;
        Ok(PassageCandidates {
            exports: turn.export,
            enemies: station::Enemies::from_turn(turn.population, self.quake),
            inputs: turn.inputs,
        })
    }

    fn passage_quake(
        &mut self,
        mut quake: effects::quake::State,
        (loaded, ridley): (Option<&passage::Taken>, Option<&RidleyPlacing>),
        (content, rules): (&Content, &Rules),
    ) -> effects::quake::State {
        if loaded.is_some() {
            quake::stop(&mut quake);
        }
        if let Some(placing) = ridley {
            self.meet_the_boss(placing, content, rules);
            let actors::ceres::ShakeStop = placing.shake;
            quake::stop(&mut quake);
        }
        quake
    }

    fn passage_pad(
        &self,
        moved: &mut player::movement::Samus,
        report: &rooms::doors::Report,
        rules: &Rules,
    ) -> actors::ceres::PadAndCover {
        if report.runs[Activity::Projectiles] {
            self.station.pad(moved, rules)
        } else {
            self.station.pad_and_cover
        }
    }
}

#[cfg(test)]
mod tests;
