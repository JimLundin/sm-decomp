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
pub mod room_video;
pub mod samus;
pub(crate) mod samus_picture;
pub mod save_snapshot;
pub mod shaft;
mod start;
pub mod station;
pub mod warning;
pub mod warning_drawing;
pub mod zebes;

pub use crate::exact::encode::display::{FrontScrollSink, RoomDisplay};
pub use crate::exact::encode::room::shaft::ShaftBackground;
pub use crate::exact::encode::sprites::RidleyBodySink;
pub use crate::production::systems::shaft_picture::ShaftPictureSink;
pub use hud::{HudFrame, UnproducedInput};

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
use actors::bosses::ridley::RidleyPlacing;
use actors::bosses::ridley::waking::RidleyContent;
use actors::shaft::rotation::ElevatorLock;
use flow::modes::{HandOn, Mode};
use passage::{Passing, Timing};
use player::PlayerReport;
use player::appearance::Figure;
use player::health::PlayedFrame;
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{ColourGroup, Exports};
use serde::{Deserialize, Serialize};
use station::Report as StationReport;
use types::suit::Suit;
use types::{Buttons, Parity, Set};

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
    pub items: player::equipment::Equipment,
    pub parity: Parity,
    pub liquid: player::appearance::Liquid,
    pub activities: Set<player::appearance::Activity>,
    pub charge: player::appearance::Charge,
    pub suit: Suit,
    pub grapple: player::appearance::GrappleActivity,
    pub camera_frame: CameraFrame,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Content {
    pub effect_bank: sound::EffectBank,
    pub cartridge_format: crate::exact::save_files::Format,
    pub clock_figures: data::assets::countdown::Figures,
    pub standing: Option<data::assets::samus::body::Standing>,
    #[serde(serialize_with = "serialize_track")]
    pub shaft_track: Option<shaft::Track>,
    pub graphics: Option<std::sync::Arc<data::assets::RoomGraphics>>,
    pub wall_jump_dust_art: Option<data::assets::samus::WallJumpDustArt>,
    pub depths: data::assets::actors::DrawingDepths,
    pub door_program: actors::door::DoorProgram,
    pub vent_content: actors::vent::VentContent,
    pub overlay_program: actors::shaft::overlay::OverlayProgram,
    pub pad_program: actors::shaft::pad::PadProgram,
    pub shaft_burst_art: Option<shaft::BurstArt>,
    pub movement: MovementContent,
    pub appearance: AppearanceContent,
    pub samus_uploads: Option<std::sync::Arc<[data::assets::samus::TileUpload]>>,
    #[serde(with = "serde_big_array::BigArray")]
    pub colour_groups: [ColourGroup; PALETTE_SLOTS],
    #[serde(serialize_with = "serialize_rooms")]
    pub rooms: Rooms,
    pub loader: rooms::loader::LoaderContent,
    pub owner_sets: render::OwnerSets,
    pub ceres_colours: actors::population::placing::PopulationColourSets,
    pub hud: HudPictures,
    pub opening_hud: Option<(::hud::OpeningFrame, ::hud::OpeningPreview)>,
    pub map: HerMap,
    pub start: scenes::arrival::Start,
    pub ridley: RidleyContent,
    pub ridley_flyby_art: Option<data::assets::ridley_flyby::Art>,
    pub ridley_ribs_art: Option<data::assets::ridley_ribs::Art>,
    pub warning: Option<warning::Content>,
    pub ridley_picture: Option<actors::bosses::ridley::art::RidleyArt>,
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
    pub ceres: actors::population::rules::Rules,
    pub arrival: scenes::arrival::Rules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub blackout: Option<super::blackout::LiveRoom>,
    pub play_time: types::PlayTime,
    pub room_tiles: ShaftBackground,
    pub samus: player::State,
    pub camera: ::camera::Camera,
    pub exposure: ::camera::ExposureState,
    pub health: player::health::State,
    pub hud: ::hud::HudState,
    pub passage: passage::State,
    pub sender: sound::SenderCheckpoint,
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
    pub sound_offers: player::PlayerSoundOffers,
    pub effect_writes: sound::EffectServiceResult,
    pub effects: Vec<sound::EffectOfferResult>,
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
    fn quiet(doors: rooms::doors::Report) -> Self {
        Self {
            cartridge_work: None,
            serviced_vram: Vec::new(),
            movement: None,
            samus_body: None,
            sound_offers: player::PlayerSoundOffers::NONE,
            effect_writes: sound::EffectServiceResult::default(),
            effects: Vec::new(),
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
    Player(player::Unplayed<tilemap::MotionRefusal>),
    Blocks(tilemap::ScrollRefusal),
    ScrollPlayer(play::ScrollPlayerUnsupported),
    CameraRoom,
    CameraTurn,
    ProgressTurn,
    RoomSound(play::RoomSoundRefusal),
    Sound(sound::EffectRefusal),
    Geometry,
    Load(LoadFault),
    RoomLoad(rooms::RoomLoadRefusal),
    RoomLoadCompletion(rooms::doors::RoomLoadCompletionRefusal),
    UnansweredRoomLoad(rooms::doors::UnansweredRoomLoad),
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
    SamusTileUpload(data::assets::samus::TilesId),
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
    sounds: sound::PopulationSoundOffers,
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
        let _ = self
            .station
            .escape_shaft
            .as_ref()
            .map(|shaft| shaft.validate_cursor(content))
            .transpose()?;
        let passing = frame.passing;
        let turn = play::RoomTurn::of(self.arrival.room_preparation(), &self.passage.doors);
        let mut output = turn.run(frame::RoomWork {
            state: self,
            owners: (&mut *room_video, clock, progress),
            frame,
            admitted: (content, rules, sinks),
        })?;
        sinks.display.receive((), || -> Result<(), Fault> {
            warning_drawing::publish(&mut room_video.video, output.station.warning.as_ref())?;
            self.prepare_affine(room_video, &output.station, content)
        })?;
        if passing.timing.publishes() {
            sinks
                .display
                .receive((), || Self::publish_sprites(room_video, content))?;
            output.serviced_vram =
                room_video.publish_room(content.standing.as_ref(), sinks.display)?;
            sinks.display.receive((), || room_video.publish_flyby())?;
        }
        Ok(output)
    }

    fn prepare_affine(
        &self,
        room_video: &mut RoomVideo,
        station: &StationReport,
        content: &Content,
    ) -> Result<(), Fault> {
        let entry = &self.passage.room.entry;
        if entry.view.affine() {
            crate::exact::encode::plane::room_affine(
                &mut room_video.video,
                entry.view.transform(),
                entry.displayed,
            );
        }
        let Some(effects) = station.ridley.as_ref().and_then(|run| run.getaway) else {
            return Ok(());
        };
        room_video.prepare_flyby(effects.view, content.ridley_flyby_art.as_ref())
    }

    fn publish_sprites(room_video: &mut RoomVideo, content: &Content) -> Result<(), Fault> {
        room_video.publish_sprites()?;
        let Some(uploads) = &content.samus_uploads else {
            return Ok(());
        };
        room_video
            .video
            .transfer_samus_tiles(uploads)
            .map_err(Fault::SamusTileUpload)?;
        room_video.video.batch.samus_tiles = crate::state::video::SamusTileUploads::default();
        Ok(())
    }

    fn play(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &mut Progress),
        turn: Frame<'_>,
        (content, rules, sinks): (&Content, &Rules, PictureSinks),
    ) -> Result<Outputs, Fault> {
        let inputs = turn.inputs;
        let Passing { timing, admitted } = turn.passing;
        let Suit::Power = inputs.items.suit() else {
            return Err(Fault::Suit);
        };
        let (candidates, sound) =
            self.play_actors_and_samus((turn, *clock, progress), (content, rules))?;
        let (candidate, random, uploads) = self.prepare_ordinary_candidate(candidates, content)?;
        let mut receivers = frame::OrdinaryReceivers {
            state: self,
            turn,
            clock: *clock,
            progress,
            content,
            rules,
        };
        let samples = play::ordinary_samples(&mut receivers, candidate)?;
        let clock_picture =
            room_video.draw_clock(content, samples.hud_outputs().countdown.picture, *timing)?;
        let play::OrdinaryDoors {
            candidate: selected,
            camera,
            body: (body, shaft_picture),
            hud_state,
            hud_outputs,
            quake,
            draw_shake,
            shaken,
            reach,
            doors,
        } = play::ordinary_doors(&mut receivers, samples)?;
        let mut enemies = selected.enemies;
        let shaft_update = enemies.shaft_update(content)?;
        let mut her = selected.player.report;
        let health = selected.health;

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
        let (door_state, room, report) = doors.into_parts().map_err(Fault::UnansweredRoomLoad)?;
        let effects =
            frame::ordinary_effects(sound, admitted, &her, (health.warning_sound, &hud_outputs))?;
        self.sender = effects.sender.into_state();

        self.prepare_play_tiles(room_video, uploads, (content, &camera, shaken.front, sinks));

        let samus = selected.movement;
        self.samus.played(samus, &her, JumpButton::of(inputs.held));
        self.station.pad_and_cover = selected.pad_and_cover;
        self.camera = camera;
        self.passage.doors = door_state;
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
            (*timing, quake, shaken, shaft_update),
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
            sound_offers: her.sound_offers,
            effects: effects.offers,
            effect_writes: effects.writes,
            contact: her.contact,
            health: Some(health),
            hud: Some(hud_outputs),
            early_map_position: Some(selected.player.early_map_position),
            station: StationReport::played(enemies, sprites.door),
            next_mode: arrival_mode
                .or_else(|| blackout_handoff.as_ref().map(|handoff| handoff.owner)),
            blackout_handoff,
            quake: Some(shaken),
            ..Outputs::quiet(report)
        })
    }

    fn prepare_ordinary_candidate(
        &self,
        candidates: OrdinaryCandidates,
        content: &Content,
    ) -> Result<
        (
            frame::OrdinaryCandidate,
            shared_random::RandomSequence,
            Option<crate::state::video::SamusTileUploads>,
        ),
        Fault,
    > {
        let OrdinaryCandidates {
            player,
            enemies,
            health,
            inputs:
                station::OwnerInputs {
                    random,
                    mut palette,
                },
        } = candidates;
        let uploads = samus::tiles(&player.report, content)?;
        samus_picture::publish_suit_colours(&player.report, &content.owner_sets, &mut palette)?;
        let candidate = frame::OrdinaryCandidate {
            movement: player.report.samus,
            player,
            pad_and_cover: self.station.pad_and_cover,
            enemies,
            health,
            palette,
        };
        Ok((candidate, random, uploads))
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
        if let Some(pending) = uploads {
            room_video.video.batch.samus_tiles = pending;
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
        (timing, quake, shaken, shaft_update): (
            Timing,
            effects::quake::State,
            effects::quake::Effects,
            Option<shaft::EntryUpdate>,
        ),
    ) {
        if let Some(update) = shaft_update {
            update.apply(&mut self.passage.room.entry, timing);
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

    const fn elevator_lock(&self) -> actors::shaft::picture::ElevatorAtStart {
        let Some(shaft) = &self.station.escape_shaft else {
            return actors::shaft::picture::ElevatorAtStart::Unlocked;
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
    ) -> Result<(OrdinaryCandidates, play::RoomSound), Fault> {
        let mut sound = play::RoomSound::new(self.effect_sender(content)?);
        let admission = play::RoomPlayerAdmission {
            lock: self.elevator_lock().room_lock(),
            pad: self.station.pad_and_cover.pad_hold(),
        };
        let turn = admission
            .running_cut(
                play::ScheduledTurn::Admitted(station::Population {
                    state: self,
                    timing: passing.timing,
                    clock,
                    progress,
                    content,
                    rules,
                }),
                || samus::MovingPlayer {
                    state: self,
                    inputs,
                    content,
                    rules,
                },
                self.samus.movement.position,
            )
            .run(
                station::OwnerInputs {
                    random: clock.drawn(passing.timing),
                    palette: self.palette.clone(),
                },
                &mut sound,
            )?;
        let enemies = station::Enemies::from_turn(turn.population, self.quake);
        let player =
            samus::RoomTurn::from_admission(turn.player, &self.samus, admission, passing.timing);
        let health = self.health_frame(turn.encounter.hit, rules);
        Ok((
            OrdinaryCandidates {
                player,
                enemies,
                health,
                inputs: turn.inputs,
            },
            sound,
        ))
    }

    fn late_shaft_turn(
        &self,
        enemies: &mut station::Enemies,
        (her, samus): (&mut PlayerReport, &mut player::movement::Samus),
        (inputs, content): (&Inputs, &Content),
    ) -> Result<Option<actors::shaft::rotation::ElevatorLock>, Fault> {
        let Some(shaft) = &mut enemies.shaft else {
            return Ok(None);
        };
        let track = content.shaft_track.as_ref().ok_or(Fault::Escape)?;
        let start = enemies.shaft_actors.and_then(|turn| turn.start_rotation);
        let mut owner = shaft::LateReach {
            shaft,
            start,
            track,
        };
        let Some(lock) = play::late_room_reach(&self.samus.movement, *samus, &mut owner)? else {
            return Ok(None);
        };
        let clip = match lock.animation {
            actors::shaft::rotation::ElevatorAnimation::StartStanding => {
                player::appearance::StandingClip::Starts {
                    start_slowdown: inputs.liquid.start_slowdown,
                }
            }
            actors::shaft::rotation::ElevatorAnimation::Preserve => {
                player::appearance::StandingClip::Keeps
            }
        };
        let reach = player::appearance::ElevatorReach {
            side: lock.standing,
            clip,
        };
        her.reach_elevator(samus, reach, &content.appearance)
            .map_err(|player::appearance::MissingClip(figure)| {
                Fault::Player(player::Unplayed::Clip(figure))
            })?;
        Ok(Some(lock))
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
            sounds,
            mut exports,
            mut enemies,
            inputs:
                station::OwnerInputs {
                    mut random,
                    mut palette,
                },
        } = self.passage_population(passing, (*clock, progress), (content, rules))?;
        shared_random::advance_random_by(&mut random, exports.report.population_draws);
        let view = exports.scene.camera;
        let visit = play::passage_jump_history(
            &self.passage.doors,
            passing.timing.work_begun,
            &exports.report,
        );
        let play::PassageSamples {
            drawn,
            pad: pad_and_cover,
            hud: out_of_play,
        } = play::passage_samples(
            &mut frame::PassageReceivers {
                state: self,
                visit,
                pad_program: &content.pad_program,
                held: JumpButton::of(inputs.held),
                rules,
            },
            self.samus.clone(),
            &exports,
        );
        let countdown = self.hud.countdown.passage_picture(out_of_play.doors_draw);
        let clock_picture = room_video.draw_clock(content, countdown, passing.timing)?;
        self.prepare_passage_shaft_picture(
            (room_video, sinks.shaft),
            (&mut enemies, content),
            (view, drawn.movement, inputs),
        )?;
        let effects = self.passage_effects(
            (inputs, content, &passing.admitted),
            (&exports.report, visit),
            &sounds,
        )?;
        self.sender = effects.sender.into_state();
        self.station.pad_and_cover = pad_and_cover;
        self.samus.movement = drawn.movement;
        self.samus.last_draw_jump = drawn.last_draw_jump;
        self.apply_passage_view(room_video, content, (&exports, passing.timing, sinks));
        let taken = self.load_passage_room(
            (room_video, progress, sinks.display),
            exports.room_load(),
            (content, (&mut palette, &mut random)),
        )?;
        self.passage_video(
            room_video,
            (taken.as_ref(), &passing.admitted),
            (content, sinks.display),
        )?;
        Self::queue_ridley_ribs(room_video, &enemies, content)?;
        let ridley_placed = taken.as_ref().and_then(|turn| turn.placed.ridley.clone());
        self.quake = self.passage_quake(
            enemies.quake,
            (taken.as_ref(), ridley_placed.as_ref()),
            (content, rules),
        );
        let shaft_overlay_placement = taken
            .as_ref()
            .and_then(|turn| turn.placed.shaft_placement)
            .map(|placement| placement.upload);
        self.station.passed(&mut enemies, taken);
        let (doors, _, report) = exports.into_parts().map_err(Fault::UnansweredRoomLoad)?;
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
        let _ = self.hud.out_of_play(&out_of_play);
        self.finish_passage(doors, &report);
        Ok(Outputs {
            effects: effects.offers,
            effect_writes: effects.writes,
            station: station::Report {
                shaft_overlay_placement,
                ridley_placed,
                ..station::Report::from_enemies(enemies)
            },
            ..Outputs::quiet(report)
        })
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
            random: clock.drawn(passing.timing),
            palette: self.palette.clone(),
        })
        .map_err(|refusal| match refusal {
            play::PassageRefusal::Population(fault) | play::PassageRefusal::Export(fault) => fault,
        })?;
        Ok(PassageCandidates {
            sounds: turn.sounds,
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
            let actors::bosses::ridley::ShakeStop = placing.shake;
            quake::stop(&mut quake);
        }
        quake
    }
}

#[cfg(test)]
pub(super) mod tests;
