use self::room_video::RoomVideo;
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
pub use hud::{HudFrame, UnproducedInput};
pub use start::{NewGameBegins, StartContent};

use crate::production::animation::AppearanceContent;
use crate::production::content::MovementContent;
use crate::production::room_loading::{self, LoadFault, Rooms};
use crate::production::shaft::LightsFault;
use ::hud::{FrameOutputs, HerMap, HudPictures};
use actors::ceres::{ElevatorLock, Lights, RidleyContent, RidleyPlacing, RidleyRun};
use flow::modes::{HandOn, Mode};
use passage::{Admitted, Passing, Timing};
use player::PlayerReport;
use player::appearance::Figure;
use player::health::PlayedFrame;
use player::pose::Pose;
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{Activity, ColourGroup, Doors, Scene};
use serde::{Deserialize, Serialize};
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
    pub clock_picture: clock_picture::ClockPicture,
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
    pub serviced_vram: Vec<crate::state::video::VramTransfer>,
    pub movement: Option<player::movement::Outcome>,
    pub samus_body: Option<core::ops::Range<usize>>,
    pub attached_ridley_door: Option<core::ops::Range<usize>>,
    pub sounds: Vec<player::appearance::SoundOffer>,
    pub contact: Option<player::appearance::GraphicalContact>,
    pub doors: rooms::doors::Report,
    pub health: Option<PlayedFrame>,
    pub hud: Option<FrameOutputs>,
    pub early_map_position: Option<types::Position>,
    pub opening_hud: Option<::hud::UpperRow>,
    pub actor_pass: Option<actors::ceres::ActorsFrame>,
    pub ceres_doors: Vec<actors::ceres::Run>,
    pub lights: Option<Lights>,
    pub shaft_overlay_placement: Option<actors::ceres::OverlaySpriteUpload>,
    pub shaft_actors: Option<actors::ceres::OverlayTurn>,
    pub shaft_sound_offer: Option<sound::Offer>,
    pub blackout_handoff: Option<HandOn<ElevatorLock>>,
    pub next_mode: Option<Mode>,
    pub ridley: Option<RidleyRun>,
    pub warning: Option<warning::Output>,
    pub steam_hit: Option<types::Hit>,
    pub ridley_placed: Option<RidleyPlacing>,
    pub quake: Option<effects::quake::Effects>,
}

impl Outputs {
    fn from_enemies(doors: rooms::doors::Report, enemies: station::Enemies) -> Self {
        Self {
            actor_pass: enemies.frame,
            ceres_doors: enemies.doors,
            lights: enemies.lights,
            shaft_actors: enemies.shaft_actors,
            ridley: enemies.ridley,
            warning: enemies.warning,
            steam_hit: enemies.steam_hit,
            ..Self::quiet(doors)
        }
    }

    const fn quiet(doors: rooms::doors::Report) -> Self {
        Self {
            serviced_vram: Vec::new(),
            movement: None,
            samus_body: None,
            attached_ridley_door: None,
            sounds: Vec::new(),
            contact: None,
            doors,
            health: None,
            hud: None,
            early_map_position: None,
            opening_hud: None,
            actor_pass: None,
            ceres_doors: Vec::new(),
            lights: None,
            shaft_overlay_placement: None,
            shaft_actors: None,
            shaft_sound_offer: None,
            blackout_handoff: None,
            next_mode: None,
            ridley: None,
            warning: None,
            steam_hit: None,
            ridley_placed: None,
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
    ShaftRaster,
    RidleyMainScreen,
    ArrivalGraphics,
    DoorEnemyGraphics,
    NewGame,
    Escape,
    ShaftCursor,
    ShaftVentClocks,
    VideoMemory,
    ShaftSoundAllowance,
    ShaftEffectContent,
    StandingPicture(super::blackout::Fault),
    Quake,
    Lights(LightsFault),
    RidleyAttacks,
    RidleyGivesUp,
    RidleyGetawayPush,
    StationActor,
    RidleyWarning,
    SamusBody(Figure),
    WallJumpDustArt,
    RidleyPicture,
    RidleyRibs,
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

/// Selects the destination for sampled shaft sprite and platform requests.
#[derive(Clone, Copy)]
pub enum ShaftPictureSink {
    Encode,
    Discard,
}

struct Work<'a> {
    passing: &'a Passing,
    timer: rooms::doors::PassageTimer,
    content: &'a Content,
    rules: &'a Rules,
}

impl State {
    pub fn step(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        frame: Frame<'_>,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        self.step_with_shaft_picture_sink(
            (room_video, clock, progress),
            frame,
            content,
            rules,
            ShaftPictureSink::Encode,
        )
    }

    /// Runs every admitted logical visit before encoding or discarding the shaft picture.
    pub fn step_with_shaft_picture_sink(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        frame: Frame<'_>,
        content: &Content,
        rules: &Rules,
        shaft_picture: ShaftPictureSink,
    ) -> Result<Outputs, Fault> {
        let passing = frame.passing;
        let mut output = if self.arrival.preparing() {
            self.prepare((room_video, clock, progress), passing, content, rules)
        } else if matches!(self.passage.doors, Doors::Passing(_)) {
            self.pass(
                (room_video, clock, progress),
                frame,
                content,
                rules,
                shaft_picture,
            )
        } else {
            self.play(
                (room_video, clock, progress),
                frame,
                content,
                rules,
                shaft_picture,
            )
        }?;
        warning_drawing::publish(&mut room_video.video.memory.vram, output.warning.as_ref())?;
        self.prepare_affine(room_video);
        if passing.timing.publishes() {
            self.publish_sprites(room_video, content);
            output.serviced_vram = room_video.publish(content.standing.as_ref())?;
        }
        Ok(output)
    }

    fn prepare_affine(&mut self, room_video: &mut RoomVideo) {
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

    fn publish_sprites(&mut self, room_video: &mut RoomVideo, content: &Content) {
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
        content: &Content,
        rules: &Rules,
        shaft_picture_sink: ShaftPictureSink,
    ) -> Result<Outputs, Fault> {
        let inputs = turn.inputs;
        let Passing { timing, admitted } = turn.passing;
        let room = self.ordinary_room(inputs)?;
        let mut random = clock.drawn(*timing, admitted.random);
        let mut palette = self.palette.clone();
        let (player, (mut enemies, health)) = self.play_actors_and_samus(
            (turn, *clock, progress),
            (content, rules),
            (&mut random, &mut palette),
        )?;
        let mut her = player.report;
        let uploads = samus::tiles(&her, content)?;
        samus_picture::publish_suit_colours(&her, &content.owner_sets, &mut palette)?;
        let mut samus = her.samus;
        let pad_and_cover = self.station.pad(&mut samus, rules);
        let held_camera = || super::camera_semantic::subject(&samus, None);
        let subject = player.camera.unwrap_or_else(held_camera);
        let frame = super::camera_semantic::frame(subject, &room, inputs.camera_frame);
        let camera = camera::follow(self.camera, &rules.camera, &frame)?;
        let (body, shaft_picture) = self.play_body_picture(
            (&her, health, camera.position()),
            (
                &enemies,
                actors::ceres::picture::ShaftRoute::Play(timing.work_begun.began().into()),
            ),
            (inputs, content),
        )?;
        let (hud_state, hud_outputs) = self.hud_frame(
            (*clock, progress),
            &warning::countdown_input(turn.hud, enemies.warning.as_ref())?,
            hud::PostMoveHud {
                pose: samus.pose,
                position_before_pose_fit: player.early_map_position,
                energy: health.state.energy.whole,
            },
            (content, rules),
        )?;
        let clock_picture = self.draw_clock(content, hud_outputs.countdown.picture, *timing)?;
        let mut quake = ridley::flyby_effects(&enemies, &mut samus, content, &mut palette)?;
        let elevator_reach =
            self.late_shaft_turn(&mut enemies, (&mut her, &mut samus), (inputs, content))?;
        let draw_shake = effects::quake::drawn_offset(quake, effects::quake::Time::Running);
        let shaken = quake::update(&mut quake)?;
        let doors = self.passage.in_play(
            &her,
            passage::scene(&samus, &camera, &palette),
            &Work {
                passing: turn.passing,
                timer: hud::countdown_begun(&hud_state),
                content,
                rules,
            },
        )?;

        self.queue_ridley_ribs(room_video, &enemies, content)?;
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
            room_video,
            &mut enemies,
            (&hud_state, shaft_picture, picture),
            content,
            shaft_picture_sink,
        )?;
        enemies.shake_ridley(shaken.actor_shake);
        let (doors, room, report) = doors.into_parts();
        let shaft_sound_offer = self.shaft_outputs(enemies.shaft_actors, &report, admitted)?;

        self.prepare_play_tiles(room_video, uploads, content, &camera, shaken.front);

        self.samus
            .played(samus, &her, player::movement::JumpButton::of(inputs.held));
        self.station.pad_and_cover = pad_and_cover;
        self.camera = camera;
        self.passage.doors = doors;
        self.palette = room.palettes;
        self.prepare_room_palette(room_video, *timing);
        self.health = health.state;
        self.record_warning_progress(progress, enemies.warning.as_ref())?;
        self.hud = hud_state;
        self.clock_picture = clock_picture;
        self.finish_room_actors(room_video, &mut enemies, *timing, shaken);
        self.quake = quake;
        self.finish_room_frame(clock, report.finishing, *timing, random);
        let arrival_mode = self.after_play(progress, content, rules)?;
        let blackout_handoff = super::scene_mode::rooms_handoff(elevator_reach);
        let next_mode = arrival_mode.or(blackout_handoff.as_ref().map(|handoff| handoff.owner));
        Ok(Outputs {
            movement: her.outcome,
            samus_body: sprites.samus,
            attached_ridley_door: sprites.door,
            sounds: her.sounds,
            contact: her.contact,
            health: Some(health),
            hud: Some(hud_outputs),
            early_map_position: Some(player.early_map_position),
            shaft_sound_offer,
            blackout_handoff,
            next_mode,
            quake: Some(shaken),
            ..Outputs::from_enemies(report, enemies)
        })
    }

    fn draw_clock(
        &self,
        content: &Content,
        countdown: ::hud::CountdownPicture,
        timing: Timing,
    ) -> Result<clock_picture::ClockPicture, Fault> {
        self.clock_picture
            .play(&content.clock_figures, countdown, timing)
            .ok_or(Fault::Hud)
    }

    fn queue_ridley_ribs(
        &mut self,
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
        content: &Content,
        camera: &::camera::Camera,
        shake: effects::quake::Offset,
    ) {
        if let Some(uploads) = uploads {
            room_video.video.batch.samus_tiles = uploads;
        }
        self.prepare_play_picture(
            room_video,
            content,
            ::camera::ViewPosition(camera.position()),
            shake,
        );
    }

    fn finish_room_actors(
        &mut self,
        room_video: &mut RoomVideo,
        enemies: &mut station::Enemies,
        timing: Timing,
        quake: effects::quake::Effects,
    ) {
        if let Some(shaft) = &enemies.shaft {
            shaft.update_entry(&mut self.passage.room.entry, timing);
        }
        self.station.ran(enemies);
        self.prepare_ordinary_back_scroll(room_video, Some(quake), timing.publishes);
    }

    fn finish_room_frame(
        &mut self,
        clock: &mut frame::State,
        finishing: rooms::doors::Finishing,
        timing: Timing,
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
        (random, palette): (&mut shared_random::RandomSequence, &mut Palettes),
    ) -> Result<(samus::RoomTurn, (station::Enemies, PlayedFrame)), Fault> {
        let locked = self.elevator_locked();
        let at_start = if locked {
            None
        } else {
            self.enemy_contact(content)?
        };
        let enemies = self.enemies(
            (
                (station::Running::Play(at_start.as_ref()), passing.timing),
                clock,
                progress,
            ),
            (content, rules),
            (random, palette),
        )?;
        let hit = enemies.contact();
        let blocking = enemies
            .frame
            .as_ref()
            .map(|frame| frame.blocking.clone())
            .unwrap_or_default();
        let played = (enemies, self.health_frame(hit, rules));
        if locked || self.station.pad_and_cover.holds_her() {
            Ok((samus::RoomTurn::held(&self.samus), played))
        } else {
            let energy = self.energy_the_hit_leaves(hit);
            self.her_frame(
                (inputs, &blocking),
                samus::content(content, rules),
                (hit, energy),
            )
            .map(|her| (her, played))
        }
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
        let Some(lock) =
            shaft.late_turn(start, track, (samus, self.samus.movement.choices.latest))?
        else {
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
        content: &Content,
        rules: &Rules,
        shaft_picture_sink: ShaftPictureSink,
    ) -> Result<Outputs, Fault> {
        let mut random = clock.drawn(passing.timing, passing.admitted.random);
        let mut before = self.palette.clone();
        let early = self.brightening_actors(
            (passing.timing, *clock, progress),
            (content, rules),
            (&mut random, &mut before),
        )?;
        let mut exports = self.passage_export(&before, passing, (content, rules))?;
        let Scene {
            her,
            camera: view,
            palettes: mut palette,
            ..
        } = exports.scene.clone();
        let mut enemies = match early {
            Some(enemies) => enemies,
            None if !self.passage.doors.brightening() && exports.report.runs[Activity::Enemies] => {
                self.enemies(
                    (
                        (station::Running::Passage, passing.timing),
                        *clock,
                        progress,
                    ),
                    (content, rules),
                    (&mut random, &mut palette),
                )?
            }
            None => station::Enemies::none(self.quake),
        };
        let mut drawn = self.samus.clone();
        drawn.movement.position = her;
        if passage::draws_jump(&self.passage.doors, passing.timing, &exports.report) {
            drawn.passage_draw(player::movement::JumpButton::of(inputs.held));
        }
        let mut moved = drawn.movement;
        let pad_and_cover = self.passage_pad(&mut moved, &exports.report, rules);
        let out_of_play = hud::out_of_play(&exports.report);
        let countdown = self.hud.countdown.passage_picture(out_of_play.doors_draw);
        let clock_picture = self.draw_clock(content, countdown, passing.timing)?;
        self.prepare_passage_shaft_picture(
            room_video,
            &mut enemies,
            (view, moved, inputs),
            content,
            shaft_picture_sink,
        )?;
        let shaft_sound_offer =
            self.shaft_outputs(enemies.shaft_actors, &exports.report, &passing.admitted)?;
        self.station.pad_and_cover = pad_and_cover;
        self.samus.movement = moved;
        self.samus.last_draw_jump = drawn.last_draw_jump;
        self.apply_passage_view(
            room_video,
            content,
            &exports.scene,
            &exports.report,
            passing.timing,
        );
        let taken = self.load_passage_room(
            (room_video, progress),
            exports.room_load(),
            content,
            (&mut palette, &mut random),
        )?;
        self.passage_video(room_video, taken.as_ref(), &passing.admitted, content)?;
        self.queue_ridley_ribs(room_video, &enemies, content)?;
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
        self.prepare_room_palette(room_video, passing.timing);
        *clock = clock.after(report.finishing, random);
        self.clock_picture = clock_picture;
        self.hud.out_of_play(&out_of_play);
        self.finish_passage(doors, &report);
        Ok(Outputs {
            shaft_overlay_placement,
            shaft_sound_offer,
            ridley_placed,
            ..Outputs::from_enemies(report, enemies)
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

    fn passage_export(
        &self,
        before: &Palettes,
        passing: &Passing,
        (content, rules): (&Content, &Rules),
    ) -> Result<rooms::doors::Exports, Fault> {
        let arrival = self
            .passage
            .held()
            .map(|through| room_loading::arrival(&content.rooms.world, through))
            .transpose()
            .map_err(Fault::Load)?;
        Ok(self.passage.doors.clone().step(
            passage::scene(&self.samus.movement, &self.camera, before),
            &rooms::doors::Inputs {
                doorway: arrival,
                escape: self.escape_picture_context(),
                ..passing.doors_inputs(
                    passage::OUT_OF_PLAY,
                    hud::countdown_begun(&self.hud),
                    (&self.passage.room.music, content),
                )
            },
            &rules.doors,
        ))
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

    fn brightening_actors(
        &self,
        (timing, clock, progress): (Timing, frame::State, &Progress),
        (content, rules): (&Content, &Rules),
        (random, palette): (&mut shared_random::RandomSequence, &mut Palettes),
    ) -> Result<Option<station::Enemies>, Fault> {
        if !self.passage.doors.brightening()
            || play::admitted_brightening_turns(timing.work_begun, timing.work_done).next()
                != Some(play::BrighteningTurn::Actors)
        {
            return Ok(None);
        }
        self.enemies(
            ((station::Running::Passage, timing), clock, progress),
            (content, rules),
            (random, palette),
        )
        .map(Some)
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
