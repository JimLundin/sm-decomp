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
pub mod play_time;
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
use actors::ceres::{Lights, RidleyContent, RidleyPlacing, RidleyRun};
use passage::Passing;
use player::PlayerReport;
use player::appearance::Figure;
use player::health::PlayedFrame;
use player::pose::Pose;
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{Activity, ColourGroup, Doors, Scene};
use serde::{Deserialize, Serialize};
use types::{Buttons, Item, Parity, Set};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraInputs {
    pub screens: Vec<types::ScreenKind>,
    pub size: [u16; 2],
    pub heights: [u16; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraFrame {
    #[serde(rename = "time_stopped", serialize_with = "save_camera_time")]
    pub time: ::camera::CameraTime,
    pub lead_set: Option<::camera::LeadSetting>,
}

fn save_camera_time<S: serde::Serializer>(
    time: &::camera::CameraTime,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_bool(*time == ::camera::CameraTime::Stopped)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameActivity {
    Inactive,
    Unqualified,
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
    pub camera: CameraInputs,
    pub camera_frame: CameraFrame,
    pub activity: FrameActivity,
}

#[derive(Clone, Debug)]
pub struct Content {
    pub clock_figures: data::assets::countdown::Figures,
    pub standing: Option<crate::samus_appearance_bridge::elevator::Art>,
    pub shaft_track: Option<shaft::Track>,
    pub graphics: Option<std::sync::Arc<data::assets::RoomGraphics>>,
    pub wall_jump_dust_art: Option<data::assets::samus::WallJumpDustArt>,
    pub shaft_vent_art: Option<data::assets::shaft::VentPictures>,
    pub shaft_burst_art: Option<shaft::BurstArt>,
    pub movement: MovementContent,
    pub appearance: AppearanceContent,
    pub samus_body_art: Option<crate::samus_appearance_bridge::body::BodyArt>,
    pub colour_groups: [ColourGroup; PALETTE_SLOTS],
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

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub room_video: room_video::RoomVideo,
    pub play_time: types::PlayTime,
    pub clock_picture: clock_picture::ClockPicture,
    pub room_tiles: room_tiles::ShaftBackground,
    pub samus: player::State,
    pub camera: ::camera::Camera,
    pub health: player::health::State,
    pub hud: ::hud::HudState,
    pub progress: session::progress::Progress,
    pub passage: passage::State,
    pub shaft_sound: sound::RumbleSender,
    pub palette: Palettes,
    pub station: station::State,
    pub quake: effects::quake::State,
    pub frame: frame::State,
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
    pub ceres_doors: Vec<actors::ceres::Run>,
    pub lights: Option<Lights>,
    pub shaft_overlay_placement: Option<actors::ceres::OverlaySpriteUpload>,
    pub shaft_actors: Option<actors::ceres::OverlayTurn>,
    pub shaft_sound_offer: Option<sound::Offer>,
    pub elevator_reach: Option<actors::ceres::ElevatorLock>,
    pub next_mode: Option<session::mode::ModeKind>,
    pub ridley: Option<RidleyRun>,
    pub warning: Option<warning::Output>,
    pub steam_hit: Option<types::Hit>,
    pub ridley_placed: Option<RidleyPlacing>,
    pub quake: Option<effects::quake::Effects>,
}

impl Outputs {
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
            ceres_doors: Vec::new(),
            lights: None,
            shaft_overlay_placement: None,
            shaft_actors: None,
            shaft_sound_offer: None,
            elevator_reach: None,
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
    ShaftRaster,
    RidleyMainScreen,
    ArrivalGraphics,
    DoorEnemyGraphics,
    NewGame,
    Escape,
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

struct Work<'a> {
    passing: &'a Passing,
    timer: rooms::doors::PassageTimer,
    content: &'a Content,
    rules: &'a Rules,
}

impl State {
    pub fn step(
        &mut self,
        inputs: &Inputs,
        passing: &Passing,
        hud: &HudFrame,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        let mut output = if self.arrival.preparing() {
            self.prepare(passing, content, rules)
        } else if matches!(self.passage.doors, Doors::Passing(_)) {
            self.pass(inputs, passing, content, rules)
        } else {
            self.play(inputs, passing, hud, content, rules)
        }?;
        warning_drawing::publish(
            &mut self.room_video.video.memory.vram,
            output.warning.as_ref(),
        )?;
        let entry = &self.passage.room.entry;
        if entry.view.affine() {
            let transform = entry.view.transform();
            let video = &mut self.room_video.video;
            video.batch.registers.mode7.matrix = transform.matrix;
            video.batch.registers.mode7.centre = transform.centre;
            video.committed.mode7.matrix = entry.displayed.matrix;
            video.committed.mode7.centre = entry.displayed.centre;
            if let Some(quake) = output.quake {
                self.room_video
                    .prepare_shaft_bg2_scroll(self.camera.position(), quake.back);
            }
        }
        if passing.publishes() {
            self.room_video.publish_sprites();
            if let Some(art) = &content.samus_body_art {
                art.publish_tiles(&mut self.room_video.video);
                self.room_video.video.batch.samus_tiles =
                    crate::state::video::SamusTileUploads::default();
            }
            output.serviced_vram = self.room_video.publish(content.standing.as_ref())?;
        }
        Ok(output)
    }

    fn play(
        &mut self,
        inputs: &Inputs,
        passing: &Passing,
        hud: &HudFrame,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        let room = self.ordinary_room(inputs)?;
        let mut random = self.frame.drawn(passing);
        let mut palette = self.palette.clone();
        let (mut her, (mut enemies, health)) =
            self.play_actors_and_samus(inputs, passing, content, rules, &mut random, &mut palette)?;
        let uploads = samus::tiles(&her, content)?;
        samus_picture::publish_suit_colours(&her, &content.owner_sets, &mut palette)?;
        let mut samus = her.samus;
        let pad_and_cover = self.station.pad(&mut samus, rules);
        let frame =
            super::camera_semantic::frame(&samus, her.outcome.as_ref(), &room, inputs.camera_frame);
        let camera = self.camera.step(&rules.camera, &frame);
        let (body, shaft_picture) = self.play_body_picture(
            (&her, health, camera.position()),
            (
                &enemies,
                actors::ceres::picture::ShaftRoute::Play(passing.work_begun.began().into()),
            ),
            (inputs, content),
        )?;
        let hud = warning::countdown_input(hud, enemies.warning.as_ref())?;
        let early_map_position = her.after_moves();
        let (hud_state, hud_outputs) = self.hud_frame(
            &hud,
            hud::PostMoveHud {
                pose: samus.pose,
                position_before_pose_fit: early_map_position,
                energy: health.state.energy.whole,
            },
            ::hud::HudContent {
                look: ::hud::HudLook {
                    rules: &rules.hud,
                    pictures: &content.hud,
                },
                map: &content.map,
            },
        )?;
        let clock_picture = self
            .clock_picture
            .play(
                &content.clock_figures,
                hud_outputs.countdown.picture,
                passing.publishes,
            )
            .ok_or(Fault::Hud)?;
        let mut quake = ridley::flyby_effects(&enemies, &mut samus, content, &mut palette)?;
        let elevator_reach =
            self.late_shaft_turn(&mut enemies, &mut her, &mut samus, inputs, content)?;
        let draw_shake = effects::quake::drawn_offset(quake, effects::quake::Time::Running);
        let shaken = quake::update(&mut quake)?;
        let doors = self.passage.in_play(
            &her,
            passage::scene(&samus, &camera, &palette),
            &Work {
                passing,
                timer: hud::countdown_begun(&hud_state),
                content,
                rules,
            },
        )?;

        self.queue_ridley_ribs(&enemies, content)?;
        let sprites = self.assemble_play_picture(
            &mut enemies,
            (
                &hud_state,
                shaft_picture,
                shaft::composition::PictureFrame {
                    view: camera.position(),
                    shake: draw_shake,
                    refresh: shaken.actor_shake,
                    timer: hud_outputs.countdown.picture,
                    body,
                    held_body: None,
                    samus_turn: Some(&mut her),
                },
            ),
            content,
        )?;
        enemies.shake_ridley(shaken.actor_shake.asked());
        let shaft_sound_offer = self.shaft_outputs(enemies.shaft_actors, &doors.report, passing)?;
        let (doors, room, report) = doors.into_parts();

        self.prepare_play_tiles(uploads, content, camera.position());

        self.samus
            .played(samus, &her, player::movement::JumpButton::of(inputs.held));
        self.station.pad_and_cover = pad_and_cover;
        self.camera = camera;
        self.passage.doors = doors;
        self.palette = room.palettes;
        self.prepare_room_palette(passing.publishes);
        self.health = health.state;
        self.record_warning_progress(enemies.warning.as_ref());
        self.hud = hud_state;
        self.clock_picture = clock_picture;
        self.finish_room_actors(&mut enemies, passing.publishes());
        self.quake = quake;
        self.finish_room_frame(report.finishing, passing.publishes(), random);
        self.play_time = play_time::after_work(self.play_time, health.state, passing.work_begun);
        let next_mode = self
            .after_play(content, rules)?
            .or_else(|| super::scene_mode::rooms_mode(elevator_reach.is_some()));
        Ok(Outputs {
            movement: her.outcome,
            samus_body: sprites.samus,
            attached_ridley_door: sprites.door,
            sounds: her.sounds,
            contact: her.contact,
            health: Some(health),
            hud: Some(hud_outputs),
            early_map_position: Some(early_map_position),
            ceres_doors: enemies.doors,
            lights: enemies.lights,
            shaft_actors: enemies.shaft_actors,
            shaft_sound_offer,
            elevator_reach,
            next_mode,
            ridley: enemies.ridley,
            warning: enemies.warning,
            steam_hit: enemies.steam_hit,
            quake: Some(shaken),
            ..Outputs::quiet(report)
        })
    }

    fn queue_ridley_ribs(
        &mut self,
        enemies: &station::Enemies,
        content: &Content,
    ) -> Result<(), Fault> {
        ridley_ribs::queue(
            &mut self.room_video.video.batch,
            enemies.ridley.as_ref(),
            content.ridley_ribs_art.as_ref(),
        )
    }

    fn prepare_play_tiles(
        &mut self,
        uploads: Option<crate::state::video::SamusTileUploads>,
        content: &Content,
        view: types::Position,
    ) {
        if let Some(uploads) = uploads {
            self.room_video.video.batch.samus_tiles = uploads;
        }
        self.prepare_bg1(content, view);
    }

    fn finish_room_actors(&mut self, enemies: &mut station::Enemies, publishes: bool) {
        if let Some(shaft) = &enemies.shaft {
            shaft.update_entry(&mut self.passage.room.entry, publishes.into());
        }
        self.station.ran(enemies);
    }

    const fn finish_room_frame(
        &mut self,
        finishing: rooms::doors::Finishing,
        publishes: bool,
        random: shared_random::RandomSequence,
    ) {
        let finishing = if self.station.escape_shaft.is_some() && !publishes {
            rooms::doors::Finishing::Overrun
        } else {
            finishing
        };
        self.frame = self.frame.after(finishing, random);
    }

    fn elevator_lock(&self) -> actors::ceres::picture::ElevatorAtStart {
        self.station
            .escape_shaft
            .as_ref()
            .map(|shaft| shaft.locked)
            .unwrap_or(actors::ceres::picture::ElevatorAtStart::Unlocked)
    }

    fn elevator_locked(&self) -> bool {
        self.elevator_lock().is_locked()
    }

    fn play_actors_and_samus(
        &self,
        inputs: &Inputs,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
        random: &mut shared_random::RandomSequence,
        palette: &mut Palettes,
    ) -> Result<(PlayerReport, (station::Enemies, PlayedFrame)), Fault> {
        let locked = self.elevator_locked();
        let at_start = if locked {
            None
        } else {
            self.enemy_contact(content)?
        };
        let enemies = self.enemies(
            station::Running::Play(at_start.as_ref()),
            random,
            passing,
            content,
            rules,
            palette,
        )?;
        let hit = enemies.contact();
        let blocking = enemies
            .frame
            .as_ref()
            .map(|frame| frame.blocking.clone())
            .unwrap_or_default();
        let played = (enemies, self.health_frame(hit, rules));
        if locked || self.station.pad_and_cover.holds_her() {
            Ok((self.samus.held(), played))
        } else {
            let energy = self.energy_the_hit_leaves(hit);
            self.her_frame(inputs, content, rules, &blocking, (hit, energy))
                .map(|her| (her, played))
        }
    }

    fn late_shaft_turn(
        &self,
        enemies: &mut station::Enemies,
        her: &mut PlayerReport,
        samus: &mut player::movement::Samus,
        inputs: &Inputs,
        content: &Content,
    ) -> Result<Option<actors::ceres::ElevatorLock>, Fault> {
        let Some(shaft) = &mut enemies.shaft else {
            return Ok(None);
        };
        let track = content.shaft_track.as_ref().ok_or(Fault::Escape)?;
        let start = enemies.shaft_actors.and_then(|turn| turn.start_rotation);
        let reach = shaft.late_turn(start, track, (samus, self.samus.movement.choices.latest))?;
        if let Some(reach) = reach {
            let clip = match reach.animation {
                actors::ceres::ElevatorAnimation::StartStanding => {
                    player::appearance::StandingClip::Starts {
                        start_slowdown: inputs.liquid.start_slowdown,
                    }
                }
                actors::ceres::ElevatorAnimation::Preserve => {
                    player::appearance::StandingClip::Keeps
                }
            };
            let reach = player::appearance::ElevatorReach {
                side: reach.standing,
                clip,
            };
            her.reach_elevator(samus, reach, &content.appearance)
                .map_err(|player::appearance::MissingClip(figure)| Fault::Clip(figure))?;
        }
        Ok(reach)
    }

    fn ordinary_room(&self, inputs: &Inputs) -> Result<::camera::Room, Fault> {
        if inputs.items[Item::VariaSuit] || inputs.items[Item::GravitySuit] {
            return Err(Fault::Suit);
        }
        Ok(self.passage.room.camera.clone())
    }

    fn pass(
        &mut self,
        inputs: &Inputs,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        let mut random = self.frame.drawn(passing);
        let mut before = self.palette.clone();
        let shaft_brightening =
            self.station.escape_shaft.is_some() && self.passage.doors.brightening();
        let early = self.brightening_actors(
            shaft_brightening,
            passing,
            content,
            rules,
            &mut random,
            &mut before,
        )?;
        let mut exports = self.passage_export(&before, passing, content, rules)?;
        let Scene {
            her,
            camera: view,
            palettes: mut palette,
            ..
        } = exports.scene.clone();
        let mut enemies = match early {
            Some(enemies) => enemies,
            None if !shaft_brightening && exports.report.runs[Activity::Enemies] => self.enemies(
                station::Running::Passage,
                &mut random,
                passing,
                content,
                rules,
                &mut palette,
            )?,
            None => station::Enemies::none(self.quake),
        };
        let mut drawn = self.samus.clone();
        drawn.movement.position = her;
        if passage::draws_jump(&self.passage.doors, passing, &exports.report) {
            drawn.passage_draw(player::movement::JumpButton::of(inputs.held));
        }
        let mut moved = drawn.movement;
        let pad_and_cover = self.passage_pad(&mut moved, &exports.report, rules);
        let out_of_play = hud::out_of_play(&exports.report);
        let countdown = self.hud.countdown.passage_picture(out_of_play.doors_draw);
        let clock_picture = self
            .clock_picture
            .play(&content.clock_figures, countdown, passing.publishes)
            .ok_or(Fault::Hud)?;
        self.prepare_passage_shaft_picture(&mut enemies, (view, moved, inputs), content)?;
        let shaft_sound_offer =
            self.shaft_outputs(enemies.shaft_actors, &exports.report, passing)?;
        self.station.pad_and_cover = pad_and_cover;
        self.samus.movement = moved;
        self.samus.last_draw_jump = drawn.last_draw_jump;
        self.apply_passage_view(content, &exports.scene, exports.report.layer_2);
        let taken =
            self.load_passage_room(exports.room_load(), content, (&mut palette, &mut random))?;
        self.passage_video(taken.as_ref(), passing, content)?;
        self.queue_ridley_ribs(&enemies, content)?;
        let ridley_placed = taken
            .as_ref()
            .and_then(|taken| taken.placed.as_ref())
            .and_then(|placed| placed.ridley.clone());
        self.quake = self.passage_quake(
            enemies.quake,
            taken.as_ref(),
            ridley_placed.as_ref(),
            (content, rules),
        );
        let shaft_overlay_placement = taken
            .as_ref()
            .and_then(|taken| taken.shaft_placement)
            .map(|placement| placement.upload);
        self.station.passed(&mut enemies, taken);
        let (doors, _, report) = exports.into_parts();
        self.camera = camera::passage_lead(self.camera, &report, inputs.camera_frame);
        self.palette = palette;
        self.prepare_room_palette(passing.publishes);
        self.frame = self.frame.after(report.finishing, random);
        self.clock_picture = clock_picture;
        self.hud.out_of_play(&out_of_play);
        self.finish_passage(doors, &report);
        Ok(Outputs {
            ceres_doors: enemies.doors,
            lights: enemies.lights,
            shaft_overlay_placement,
            shaft_actors: enemies.shaft_actors,
            shaft_sound_offer,
            ridley: enemies.ridley,
            warning: enemies.warning,
            steam_hit: enemies.steam_hit,
            ridley_placed,
            ..Outputs::quiet(report)
        })
    }
    fn shaft_outputs(
        &mut self,
        turn: Option<actors::ceres::OverlayTurn>,
        doors: &rooms::doors::Report,
        passing: &Passing,
    ) -> Result<Option<sound::Offer>, Fault> {
        shaft_sound::turn(
            &mut self.shaft_sound,
            turn,
            doors,
            passing.audio.shaft_reply,
        )
    }

    fn passage_export(
        &self,
        before: &Palettes,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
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
        loaded: Option<&passage::Taken>,
        ridley: Option<&RidleyPlacing>,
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
        shaft_brightening: bool,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
        random: &mut shared_random::RandomSequence,
        palette: &mut Palettes,
    ) -> Result<Option<station::Enemies>, Fault> {
        let runs = if shaft_brightening {
            passing.work_begun.began()
        } else {
            passage::enemies_run_before_fade(&self.passage.doors, passing)
        };
        runs.then(|| {
            self.enemies(
                station::Running::Passage,
                random,
                passing,
                content,
                rules,
                palette,
            )
        })
        .transpose()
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
