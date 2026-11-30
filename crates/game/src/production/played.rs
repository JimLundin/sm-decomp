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
mod samus_picture;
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
pub(super) use samus::animation_inputs;
pub use start::NewGameBegins;

use crate::production::CameraRules;
use crate::production::animation::AppearanceContent;
use crate::production::connected::inputs::Inputs;
use crate::production::content::MovementContent;
use crate::production::room_loading::{self, LoadFault, Rooms};
use crate::production::shaft::LightsFault;
use boss_ceres_ridley::{Lights, RidleyContent, RidleyPlacing, RidleyRun};
use interface_hud::{FrameOutputs, HerMap, HudPictures};
use passage::Passing;
use samus_appearance::Figure;
use types::{Item, Pose};
use world_doors::{Activity, COLOURS, ColourGroup, Doors, Palette, RoomCall, Scene};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub clock_figures: data::assets::countdown::Figures,
    pub standing: Option<crate::samus_appearance_bridge::elevator::Art>,
    pub shaft_track: Option<shaft::Track>,
    pub shaft_overlay_art: Option<data::assets::shaft::Shaft>,
    pub wall_jump_dust_art: Option<data::assets::samus::WallJumpDustArt>,
    pub shaft_vent_art: Option<data::assets::shaft::VentPictures>,
    pub shaft_burst_art: Option<shaft::BurstArt>,
    pub shaft_effects: Vec<u16>,
    pub shaft_raster: Option<[data::assets::countdown::IndirectHdmaProgram; 3]>,
    pub ridley_main_screen: Option<data::dma::DirectHdmaProgram>,
    pub arrival_graphics: Option<data::assets::landing_site::Graphics>,
    pub arrival_beam_tiles: Option<(data::dma::BusAddress, Vec<u16>)>,
    pub arrival_overlay: Option<Box<[u8; data::assets::shaft::OVERLAY_BYTES]>>,
    pub movement: MovementContent,
    pub appearance: AppearanceContent,
    pub samus_body_art: Option<crate::samus_appearance_bridge::body::BodyArt>,
    pub colour_groups: [ColourGroup; COLOURS],
    pub rooms: Rooms,
    pub hud: HudPictures,
    pub opening_hud: Option<(interface_hud::OpeningFrame, interface_hud::OpeningPreview)>,
    pub map: HerMap,
    pub start: screens_arrival::Start,
    pub ridley: RidleyContent,
    pub ridley_ribs_art: Option<data::assets::ridley_ribs::Art>,
    pub warning: Option<warning::Content>,
    pub ridley_picture: Option<data::assets::ridley_picture::Art>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub movement: samus_movement::Rules,
    pub appearance: samus_appearance::Rules,
    pub camera: CameraRules,
    pub doors: world_doors::Rules,
    pub health: samus_health::Rules,
    pub hud: interface_hud::Rules,
    pub ceres: boss_ceres_ridley::Rules,
    pub arrival: screens_arrival::Rules,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub room_video: room_video::RoomVideo,
    pub play_time: types::PlayTime,
    pub clock_picture: clock_picture::ClockPicture,
    pub room_tiles: room_tiles::ShaftBackground,
    pub samus: samus::State,
    pub camera: world_camera::Camera,
    pub health: samus_health::State,
    pub hud: interface_hud::HudState,
    pub progress: run_progress::Progress,
    pub passage: passage::State,
    pub shaft_sound: shaft_sound::State,
    pub palette: Palette,
    pub station: station::State,
    pub quake: world_quake::State,
    pub frame: frame::State,
    pub arrival: arrival::State,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outputs {
    pub serviced_vram: Vec<crate::state::video::VramTransfer>,
    pub movement: Option<samus_movement::Outcome>,
    pub samus_body: Option<core::ops::Range<usize>>,
    pub attached_ridley_door: Option<core::ops::Range<usize>>,
    pub sounds: Vec<samus_appearance::SoundOffer>,
    pub doors: world_doors::Report,
    pub health: Option<samus_health::PlayedFrame>,
    pub hud: Option<FrameOutputs>,
    pub opening_hud: Option<interface_hud::UpperRow>,
    pub ceres_doors: Vec<boss_ceres_ridley::Run>,
    pub lights: Option<Lights>,
    pub shaft_overlay_placement: Option<boss_ceres_ridley::OverlaySpriteUpload>,
    pub shaft_actors: Option<boss_ceres_ridley::OverlayTurn>,
    pub shaft_sound_offer: Option<audio_transport::Offer>,
    pub elevator_reach: Option<boss_ceres_ridley::ElevatorLock>,
    pub ridley: Option<RidleyRun>,
    pub warning: Option<warning::Output>,
    pub steam_hit: Option<types::Hit>,
    pub ridley_placed: Option<RidleyPlacing>,
    pub quake: Option<world_quake::Effects>,
}

impl Outputs {
    const fn quiet(doors: world_doors::Report) -> Self {
        Self {
            serviced_vram: Vec::new(),
            movement: None,
            samus_body: None,
            attached_ridley_door: None,
            sounds: Vec::new(),
            doors,
            health: None,
            hud: None,
            opening_hud: None,
            ceres_doors: Vec::new(),
            lights: None,
            shaft_overlay_placement: None,
            shaft_actors: None,
            shaft_sound_offer: None,
            elevator_reach: None,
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
    Refused(samus_movement::Refused<super::world::Refusal>),
    Load(LoadFault),
    Suit,
    NewArea,
    Hud,
    HudInput(UnproducedInput),
    HudStartup,
    ArrivalNews,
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
        if passing.publishes {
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
        let mut palette = self.palette;
        let (mut her, (mut enemies, health)) =
            self.play_actors_and_samus(inputs, passing, content, rules, &mut random, &mut palette)?;
        let uploads = her.tiles(content)?;
        her.publish_suit_colours(&mut palette);
        let mut samus = her.samus;
        let pad_and_cover = self.station.pad(&mut samus, rules);
        let camera = self.followed(&room, &her, &samus, inputs.camera_frame, rules);
        let draw_at = passing
            .work_begun
            .then(|| samus_picture::draw_facts(inputs));
        let body = self.ordinary_fight_body(&her, health, camera.position(), draw_at, content)?;
        let hud = warning::countdown_input(hud, enemies.warning.as_ref())?;
        let (hud_state, hud_outputs) = self.hud_frame(
            &hud,
            &samus,
            her.after_moves(),
            health.state,
            content,
            rules,
        )?;
        let clock_picture = self
            .clock_picture
            .play(
                &content.clock_figures,
                hud_outputs.countdown.picture,
                passing.publishes,
            )
            .ok_or(Fault::Hud)?;
        let mut quake = ridley::flyby_effects(&enemies, &mut samus, &mut palette);
        let elevator_reach =
            self.late_shaft_turn(&mut enemies, &mut her, &mut samus, inputs, content)?;
        let draw_shake = world_quake::drawn_offset(quake, world_quake::Time::Running);
        let shaken = quake::update(&mut quake)?;
        let doors = self.passage.in_play(
            &her,
            hud::countdown_begun(&hud_state),
            &passage::scene(&samus, &camera, &palette),
            passing,
            content,
            rules,
        )?;

        self.queue_ridley_ribs(&enemies, content)?;
        let sprites = self.assemble_play_picture(
            &mut enemies,
            (&hud_state, &hud_outputs),
            (camera.position(), body),
            passing.work_begun.then_some(&mut her),
            (draw_shake, shaken.actors_asked),
            content,
        )?;
        enemies.shake_ridley(shaken.actors_asked);
        let shaft_sound_offer = self.shaft_outputs(enemies.shaft_actors, &doors.report, passing)?;

        self.prepare_play_tiles(uploads, content, camera.position());

        self.samus
            .played(samus, &her, samus::jump_button(inputs.held));
        self.station.pad_and_cover = pad_and_cover;
        self.camera = camera;
        warning::record_progress(&mut self.progress, enemies.warning.as_ref());
        self.passage.doors = doors.doors;
        self.palette = doors.scene.palette;
        self.prepare_room_palette(passing.publishes);
        self.health = health.state;
        self.hud = hud_state;
        self.clock_picture = clock_picture;
        self.finish_room_actors(&mut enemies, passing.publishes);
        self.quake = quake;
        self.finish_room_frame(doors.report.finishing, passing.publishes, random);
        self.play_time = play_time::after_work(self.play_time, health.state, passing.work_begun);
        self.after_play(content, rules);
        Ok(Outputs {
            movement: her.outcome,
            samus_body: sprites.samus,
            attached_ridley_door: sprites.door,
            sounds: her.sounds,
            health: Some(health),
            hud: Some(hud_outputs),
            ceres_doors: enemies.doors,
            lights: enemies.lights,
            shaft_actors: enemies.shaft_actors,
            shaft_sound_offer,
            elevator_reach,
            ridley: enemies.ridley,
            warning: enemies.warning,
            steam_hit: enemies.steam_hit,
            quake: Some(shaken),
            ..Outputs::quiet(doors.report)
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
            shaft.update_entry(&mut self.passage.room.entry, publishes);
        }
        self.station.ran(enemies);
    }

    const fn finish_room_frame(
        &mut self,
        finishing: world_doors::Finishing,
        publishes: bool,
        random: types::RandomSequence,
    ) {
        let finishing = if self.station.escape_shaft.is_some() && !publishes {
            world_doors::Finishing::Overrun
        } else {
            finishing
        };
        self.frame = self.frame.after(finishing, random);
    }

    fn elevator_locked(&self) -> bool {
        self.station
            .escape_shaft
            .as_ref()
            .is_some_and(|shaft| shaft.locked)
    }

    fn play_actors_and_samus(
        &self,
        inputs: &Inputs,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
        random: &mut types::RandomSequence,
        palette: &mut Palette,
    ) -> Result<(samus::Her, (station::Enemies, samus_health::PlayedFrame)), Fault> {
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
        let blocking = enemies.blocking.clone();
        let between = samus::Between {
            played: (enemies, self.health_frame(hit, rules)),
            hit,
            energy: self.energy_the_hit_leaves(hit, rules),
        };
        if locked || self.station.pad_and_cover.holds_her() {
            Ok((self.samus.held(), between.played))
        } else {
            self.her_frame(inputs, content, rules, &blocking, |_| Ok(between))
        }
    }

    fn late_shaft_turn(
        &self,
        enemies: &mut station::Enemies,
        her: &mut samus::Her,
        samus: &mut samus_movement::Samus,
        inputs: &Inputs,
        content: &Content,
    ) -> Result<Option<boss_ceres_ridley::ElevatorLock>, Fault> {
        let Some(shaft) = &mut enemies.shaft else {
            return Ok(None);
        };
        let track = content.shaft_track.as_ref().ok_or(Fault::Escape)?;
        let start = enemies.shaft_actors.and_then(|turn| turn.start_rotation);
        let reach = shaft.late_turn(start, track, samus, self.samus.movement.choices.latest)?;
        if let Some(reach) = reach {
            let clip = match reach.animation {
                boss_ceres_ridley::ElevatorAnimation::StartStanding => {
                    samus_appearance::StandingClip::Starts {
                        start_slowdown: inputs.liquid.start_slowdown,
                    }
                }
                boss_ceres_ridley::ElevatorAnimation::Preserve => {
                    samus_appearance::StandingClip::Keeps
                }
            };
            let reach = samus_appearance::ElevatorReach {
                side: reach.standing,
                clip,
            };
            her.reach_elevator(samus, reach, &content.appearance)?;
        }
        Ok(reach)
    }

    fn ordinary_room(&self, inputs: &Inputs) -> Result<world_camera::Room, Fault> {
        if inputs.items[Item::VariaSuit] || inputs.items[Item::GravitySuit] {
            return Err(Fault::Suit);
        }
        camera::room(&self.passage.room.camera)
    }

    fn pass(
        &mut self,
        inputs: &Inputs,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        let mut random = self.frame.drawn(passing);
        let mut before = self.palette;
        let shaft_brightening =
            self.station.escape_shaft.is_some() && passage::is_brightening(self.passage.doors);
        let early = self.brightening_actors(
            shaft_brightening,
            passing,
            content,
            rules,
            &mut random,
            &mut before,
        )?;
        let exports = self.passage_export(&before, passing, content, rules)?;
        let Scene {
            her,
            seen,
            camera: view,
            mut palette,
        } = exports.scene;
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
        let mut moved = self.samus.movement;
        moved.position = her;
        let last_draw_jump = self.passage_jump(&mut moved, inputs, passing, &exports.report);
        let pad_and_cover = self.passage_pad(&mut moved, &exports.report, rules);
        let out_of_play = hud::out_of_play(&exports.report);
        let countdown = self.hud.countdown.passage_picture(out_of_play.doors_draw);
        let clock_picture = self
            .clock_picture
            .passage(&content.clock_figures, countdown, passing)
            .ok_or(Fault::Hud)?;
        let mut loaded = self.load_passage_contents(
            &exports.report,
            passing,
            content,
            &mut palette,
            &mut random,
        )?;
        self.queue_ridley_ribs(&enemies, content)?;
        self.prepare_passage_shaft_picture(&mut enemies, view, moved, inputs, content)?;
        let shaft_sound_offer =
            self.shaft_outputs(enemies.shaft_actors, &exports.report, passing)?;
        let ridley_placed = loaded.actors.as_ref().and_then(|placed| placed.ridley);
        let shaft_overlay_placement = loaded.shaft_placement.map(|placement| placement.upload);
        self.quake = self.passage_quake(
            enemies.quake,
            exports.report.call,
            ridley_placed,
            content,
            rules,
        );
        self.pass_station(&mut enemies, &mut loaded, pad_and_cover);
        self.samus.movement = moved;
        self.samus.last_draw_jump = last_draw_jump;
        self.apply_passage_view(content, view, seen, exports.report.layer_2);
        self.camera = camera::passage_lead(self.camera, exports.report.call, inputs.camera_frame);
        self.palette = palette;
        self.prepare_room_palette(passing.publishes);
        self.frame = self.frame.after(exports.report.finishing, random);
        self.clock_picture = clock_picture;
        self.hud.out_of_play(&out_of_play);
        self.finish_passage(&exports, loaded, passing, content);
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
            ..Outputs::quiet(exports.report)
        })
    }
    fn shaft_outputs(
        &mut self,
        turn: Option<boss_ceres_ridley::OverlayTurn>,
        doors: &world_doors::Report,
        passing: &Passing,
    ) -> Result<Option<audio_transport::Offer>, Fault> {
        let (sound, offer) = self
            .shaft_sound
            .next(turn, doors, passing.audio.shaft_reply)?;
        self.shaft_sound = sound;
        Ok(offer)
    }

    fn passage_export(
        &self,
        before: &Palette,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<world_doors::Exports, Fault> {
        let arrival = self
            .passage
            .held()
            .map(|through| room_loading::arrival(&content.rooms.world, through))
            .transpose()
            .map_err(Fault::Load)?;
        Ok(self.passage.doors.step(
            passage::scene(&self.samus.movement, &self.camera, before),
            &passage::doors_inputs(
                passage::OUT_OF_PLAY,
                hud::countdown_begun(&self.hud),
                arrival,
                passing,
                content,
            ),
            &rules.doors,
        ))
    }

    fn passage_quake(
        &mut self,
        mut quake: world_quake::State,
        call: Option<RoomCall>,
        ridley: Option<RidleyPlacing>,
        content: &Content,
        rules: &Rules,
    ) -> world_quake::State {
        if matches!(call, Some(RoomCall::BuildRoom(_))) {
            quake::stop(&mut quake);
        }
        if let Some(placing) = ridley {
            self.meet_the_boss(placing, content, rules);
            let boss_ceres_ridley::ShakeStop = placing.shake;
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
        random: &mut types::RandomSequence,
        palette: &mut Palette,
    ) -> Result<Option<station::Enemies>, Fault> {
        let runs = if shaft_brightening {
            passing.work_begun
        } else {
            passage::enemies_run_before_fade(self.passage.doors, passing)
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

    fn passage_jump(
        &self,
        moved: &mut samus_movement::Samus,
        inputs: &Inputs,
        passing: &Passing,
        report: &world_doors::Report,
    ) -> samus_movement::JumpButton {
        let mut last_draw_jump = self.samus.last_draw_jump;
        if passage::draws_jump(self.passage.doors, passing, report) {
            samus::passage_jump_draw(
                &mut moved.jump_held,
                &mut last_draw_jump,
                samus::jump_button(inputs.held),
            );
        }
        last_draw_jump
    }

    fn passage_pad(
        &self,
        moved: &mut samus_movement::Samus,
        report: &world_doors::Report,
        rules: &Rules,
    ) -> boss_ceres_ridley::PadAndCover {
        if report.runs[Activity::Projectiles] {
            self.station.pad(moved, rules)
        } else {
            self.station.pad_and_cover
        }
    }
}

#[cfg(test)]
mod tests;
