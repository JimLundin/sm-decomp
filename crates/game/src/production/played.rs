use self::room_video::RoomVideo;
use super::contacts;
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
pub(in crate::production) mod start;
pub mod station;
pub mod warning;
pub mod warning_drawing;
pub mod zebes;

use crate::exact::encode::display::ShaftScroll;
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
use ::hud::{FrameOutputs, HudPictures, SamusMap};
use actors::bosses::ridley::RidleyPlacing;
use actors::bosses::ridley::waking::RidleyContent;
use actors::shaft::rotation::ElevatorLock;
use flow::modes::{HandOn, Mode};
use passage::Passing;
use player::appearance::Figure;
use player::health::PlayedFrame;
use render::Palettes;
use rooms::doors::{Exports, StepParts};
use serde::{Deserialize, Serialize};
use types::suit::Suit;
use types::{Buttons, Parity, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraFrame {
    pub time: ::camera::CameraTime,
    pub lead_set: Option<::camera::LeadSetting>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs {
    pub held: Buttons,
    pub pressed: Buttons,
    #[serde(default)]
    pub physical: Option<frame::PhysicalControls>,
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
pub struct OpeningHudArt {
    pub frame: ::hud::OpeningFrame,
    pub preview: ::hud::OpeningPreview,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Content {
    pub effect_bank: sound::EffectBank,
    pub cartridge_format: crate::exact::save_files::Format,
    pub clock_figures: data::assets::countdown::Figures,
    pub standing: Option<data::assets::samus::body::Standing>,
    pub shaft_track: Option<shaft::Track>,
    pub graphics: Option<Box<data::assets::RoomGraphics>>,
    pub jump_dust_art: Option<data::assets::samus::JumpDustArt>,
    pub depths: data::assets::actors::DrawingDepths,
    pub door_program: actors::door::DoorProgram,
    pub vent_content: actors::vent::VentContent,
    pub overlay_program: actors::shaft::overlay::OverlayProgram,
    pub pad_program: actors::shaft::pad::PadProgram,
    pub shaft_burst_art: Option<shaft::BurstArt>,
    pub movement: MovementContent,
    pub appearance: AppearanceContent,
    pub samus_uploads: Option<Vec<data::assets::samus::TileUpload>>,
    pub colour_groups: data::assets::hud::PassageColourGroups,
    pub rooms: Rooms,
    pub loader: rooms::loader::LoaderContent,
    pub ceres_colours: actors::population::placing::PopulationColourSets,
    pub beacon: data::assets::actors::Beacon,
    pub hud: HudPictures,
    pub opening_hud: Option<OpeningHudArt>,
    pub map: SamusMap,
    pub start: scenes::arrival::Start,
    pub ridley: RidleyContent,
    pub ridley_flyby_art: Option<data::assets::ridley_flyby::Art>,
    pub ridley_ribs_art: Option<data::assets::ridley_ribs::Art>,
    pub warning: Option<warning::Content>,
    pub encounter: Option<crate::content::encounter::Binding>,
    pub ridley_picture: Option<actors::bosses::ridley::art::RidleyArt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rules {
    pub sprites: render::budget::Rules,
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
    pub camera: ::camera::Rules,
    pub doors: rooms::doors::Rules,
    pub health: player::health::HealthRules,
    pub hud: ::hud::Rules,
    pub ceres: actors::population::rules::Rules,
    pub encounter: crate::content::encounter::Settings,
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
    pub cartridge_work: Option<front_end::CartridgeWork>,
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
    ControlBinding(types::save_files::Control),
    ControlActions,
    MissingPhysicalControls,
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
    RoomLoadCompletion(rooms::doors::CompletionRefusal),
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
    Encounter(actors::population::encounter::WarningRefusal),
    DoorContacts(contacts::Refusal),
    ActorRestore(actors::population::ActorRestoreRefusal),
    ArrivalGraphics,
    DoorEnemyGraphics,
    NewGame,
    Escape,
    VideoMemory,
    StandingPicture(super::blackout::Fault),
    Quake,
    Lights(LightsFault),
    SamusBody(Figure),
    DustArt,
    SamusTiles(Figure),
    SamusTileUpload(data::assets::samus::TilesId),
    Sprites(crate::production::sprite_budget::Refusal),
    SeedDraws,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub inputs: &'a Inputs,
    pub passing: &'a Passing,
    pub hud: HudFrame,
}

struct Work<'a> {
    passing: &'a Passing,
    timer: rooms::doors::PassageTimer,
    content: &'a Content,
    doors: rooms::doors::Rules,
}

struct OrdinaryCandidates {
    player: samus::RoomTurn,
    enemies: station::Enemies,
    health: PlayedFrame,
    inputs: station::OwnerInputs,
}

struct PreparedCandidate {
    candidate: frame::OrdinaryCandidate,
    random: shared_random::RandomSequence,
    uploads: Option<crate::state::video::SamusTileUploads>,
}

impl crate::state::video::NmiBatch {
    fn sprite_slots_from(&self, previous: render::budget::SlotsUsed) -> std::ops::Range<usize> {
        let render::budget::SlotsUsed(start) = previous;
        let render::budget::SlotsUsed(end) = self.sprites.used;
        usize::from(start)..usize::from(end)
    }
}

#[derive(Default)]
struct BodyPictures {
    ordinary: Option<Vec<player::appearance::BodyDraw>>,
    held: Option<Vec<player::appearance::BodyDraw>>,
}

struct RoomBody {
    pictures: BodyPictures,
    shaft_picture: actors::shaft::picture::ShaftPictureOpportunity,
}

struct PassageVideo {
    shaft_background: ShaftBackground,
    enemy_tiles: passage::EnemyTileTransfer,
    display: RoomDisplay,
}

struct PassageDraw {
    drawn: player::State,
    pad: actors::shaft::pad::PadAndCover,
    hud: ::hud::PassageInputs,
}

struct ActorsFinish {
    quake: effects::quake::State,
    shaken: effects::quake::Effects,
    shaft_update: Option<shaft::EntryUpdate>,
}

struct PreparedPlay {
    chosen: ChosenDoors,
    random: shared_random::RandomSequence,
    uploads: Option<crate::state::video::SamusTileUploads>,
}

struct ChosenDoors {
    doors: frame::OrdinaryDoors,
    clock_picture: Option<Vec<crate::exact::encode::sprites::ClockSprite>>,
}

struct RoomHearing<'a> {
    sound: play::RoomSound,
    admitted: &'a passage::Admitted,
}

struct StagedRoom<'a> {
    hearing: RoomHearing<'a>,
    clock_picture: Option<Vec<crate::exact::encode::sprites::ClockSprite>>,
    uploads: Option<crate::state::video::SamusTileUploads>,
    random: shared_random::RandomSequence,
}

struct DrawnRoom {
    room: RoomTurnDrawn,
    doors: Exports,
}

struct RoomTurnDrawn {
    selected: frame::OrdinaryCandidate,
    sprites: ridley_picture::Spans,
    camera: ::camera::Camera,
    hud_state: ::hud::HudState,
    hud_outputs: FrameOutputs,
    finish: ActorsFinish,
    reach: Option<ElevatorLock>,
}

struct RoomEffects {
    offers: Vec<sound::EffectOfferResult>,
    writes: sound::EffectServiceResult,
}

struct SettledRoom {
    selected: frame::OrdinaryCandidate,
    sprites: ridley_picture::Spans,
    hud_outputs: FrameOutputs,
    shaken: effects::quake::Effects,
    reach: Option<ElevatorLock>,
}

struct CommittedRoom {
    reach: Option<ElevatorLock>,
    outputs: Outputs,
}

impl SettledRoom {
    fn committed(self, report: rooms::doors::Report, effects: RoomEffects) -> CommittedRoom {
        let Self {
            selected,
            sprites,
            hud_outputs,
            shaken,
            reach,
        } = self;
        let samus = selected.player.report;
        CommittedRoom {
            reach,
            outputs: Outputs {
                movement: samus.outcome,
                samus_body: sprites.samus,
                sound_offers: samus.sound_offers,
                effects: effects.offers,
                effect_writes: effects.writes,
                contact: samus.contact,
                health: Some(selected.health),
                hud: Some(hud_outputs),
                early_map_position: Some(selected.player.early_map_position),
                station: station::Report::played(selected.enemies, sprites.door),
                quake: Some(shaken),
                ..Outputs::quiet(report)
            },
        }
    }
}

struct PassageCandidates {
    sounds: sound::PopulationSoundOffers,
    exports: Exports,
    enemies: station::Enemies,
    inputs: station::OwnerInputs,
}

impl State {
    pub fn commit(&mut self, next: Self) {
        *self = next;
    }

    pub fn place_station(&mut self, station: station::State) {
        self.station = station;
    }

    pub fn step(&mut self, work: frame::RoomTurnFrame<'_>) -> Result<Outputs, Fault> {
        self.step_room(work, None)
    }

    pub(super) fn step_room(
        &mut self,
        work: frame::RoomTurnFrame<'_>,
        contacts: Option<&mut contacts::Work<'_>>,
    ) -> Result<Outputs, Fault> {
        let room_video = work.room_video;
        let sinks = work.sinks;
        let content = work.content;
        work.turn.inputs.validate_physical_controls()?;
        room_video.check_sprites(work.rules.sprites)?;
        self.station.validate_shaft_cursor(content)?;
        room_video.route_shaft_sprites(self.station.escape_shaft.as_ref().map(|_| sinks));
        let passing = work.turn.passing;
        let turn = play::RoomTurn::of(self.arrival.room_preparation(), &self.passage.doors);
        contacts::check_turn(&self.station, turn, contacts.as_deref())?;
        let mut room_frame = frame::RoomTurnFrame { room_video, ..work };
        let output = match turn {
            play::RoomTurn::Preparation => self.prepare(&mut room_frame),
            play::RoomTurn::Passage => self.pass(room_frame),
            play::RoomTurn::Play => self.play(room_frame, contacts),
        }?;
        sinks.display.receive((), || {
            self.prepare_station(room_video, &output.station, content)
        })?;
        let result = if passing.timing.is_publishing() {
            room_video.publish_opening_bar(turn, &self.hud, &self.palette.current);
            Self::published(room_video, content, sinks.display, output)?
        } else {
            output
        };
        self.carry_shaft(room_video, sinks, passing.timing);
        Ok(result)
    }

    fn carry_shaft(
        &self,
        room_video: &mut RoomVideo,
        sinks: PictureSinks,
        timing: passage::Timing,
    ) {
        let shaft_scroll = self.station.escape_shaft.as_ref().map(|_| ShaftScroll {
            display: sinks.display,
            affine: self.passage.room.entry.view.room.affine,
            pixels: room_video.picture.prepared_front,
            publication: timing.publishes,
        });
        sinks
            .front_scroll
            .carry_shaft(&mut room_video.video, shaft_scroll);
    }

    fn published(
        room_video: &mut RoomVideo,
        content: &Content,
        display: RoomDisplay,
        output: Outputs,
    ) -> Result<Outputs, Fault> {
        room_video.publish_deferred_shaft(content)?;
        display.receive((), || Self::publish_sprites(room_video, content))?;
        let serviced_vram = room_video.publish_room(content.standing.as_ref(), display)?;
        display.receive((), || room_video.publish_flyby())?;
        Ok(Outputs {
            serviced_vram,
            ..output
        })
    }

    fn prepare_station(
        &self,
        room_video: &mut RoomVideo,
        station: &station::Report,
        content: &Content,
    ) -> Result<(), Fault> {
        warning_drawing::publish(&mut room_video.video, station.warning.as_ref())?;
        self.prepare_affine(room_video, station, content)
    }

    fn prepare_affine(
        &self,
        room_video: &mut RoomVideo,
        station: &station::Report,
        content: &Content,
    ) -> Result<(), Fault> {
        let entry = &self.passage.room.entry;
        if entry.view.is_affine() {
            crate::exact::encode::plane::room_affine(
                &mut room_video.video,
                entry.view.room.transform,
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
        room_video
            .video
            .batch
            .queue_samus_tiles(crate::state::video::SamusTileUploads::default());
        Ok(())
    }

    fn play(
        &mut self,
        mut work: frame::RoomTurnFrame<'_>,
        contacts: Option<&mut contacts::Work<'_>>,
    ) -> Result<Outputs, Fault> {
        let admitted = &work.turn.passing.admitted;
        let Suit::Power = work.turn.inputs.items.suit() else {
            return Err(Fault::Suit);
        };
        let mut sound = play::RoomSound::new(self.effect_sender(work.content)?);
        let complete = self.stage_play(&work, &mut sound, contacts)?;
        let drawn = self.draw_room(&mut work, complete.chosen.doors)?;
        let staged = StagedRoom {
            hearing: RoomHearing { sound, admitted },
            clock_picture: complete.chosen.clock_picture,
            uploads: complete.uploads,
            random: complete.random,
        };
        let committed = self.commit_room(&mut work, drawn, staged)?;
        let arrival_mode = self.after_play(&mut work)?;
        let blackout_handoff = super::scene_mode::rooms_handoff(committed.reach);
        Ok(Outputs {
            next_mode: arrival_mode
                .or_else(|| blackout_handoff.as_ref().map(|handoff| handoff.owner)),
            blackout_handoff,
            ..committed.outputs
        })
    }

    fn stage_play(
        &mut self,
        work: &frame::RoomTurnFrame<'_>,
        sound: &mut play::RoomSound,
        contacts: Option<&mut contacts::Work<'_>>,
    ) -> Result<PreparedPlay, Fault> {
        let mut state = self.hud.clone();
        let mut controls = Some(contacts::ControlsTurn::Late(&mut state));
        let candidates = self.run_room_turn(
            work,
            sound,
            contacts.map(|active| contacts::Visit {
                active,
                controls: &mut controls,
            }),
        )?;
        let prepared = self.prepare_ordinary_candidate(candidates, work.content)?;
        let frame::Drawn { body, hud } =
            frame::OrdinaryReceivers::of(self, work).drawn(prepared.candidate)?;
        let outputs = self.finish_hud(
            controls.ok_or(Fault::Hud)?,
            hud,
            crate::content::encounter::Sources {
                content: work.content,
                rules: work.rules,
            },
        )?;
        let samples = body.hud(|_| Ok::<_, Fault>(play::HudSample { state, outputs }))?;
        Ok(PreparedPlay {
            chosen: self.choose_doors(work, samples)?,
            uploads: prepared.uploads,
            random: prepared.random,
        })
    }

    fn choose_doors(
        &mut self,
        work: &frame::RoomTurnFrame<'_>,
        samples: frame::OrdinarySamples,
    ) -> Result<ChosenDoors, Fault> {
        let sets = self.passage.room.owner_sets(work.content)?;
        let receivers = frame::OrdinaryReceivers::of(self, work);
        let clock_picture = work.room_video.draw_clock(
            work.content,
            samples.hud_outputs().countdown.picture,
            sets,
        )?;
        let doors = receivers.doors(samples)?;
        Ok(ChosenDoors {
            doors,
            clock_picture,
        })
    }

    fn draw_room(
        &self,
        work: &mut frame::RoomTurnFrame<'_>,
        chosen: frame::OrdinaryDoors,
    ) -> Result<DrawnRoom, Fault> {
        let mut selected = chosen.candidate;
        let shaft_update = selected.enemies.shaft_update(work.content)?;
        let picture = shaft::composition::PictureFrame {
            view: chosen.camera.position(),
            shake: chosen.draw_shake,
            refresh: chosen.shaken.actor_shake,
            timer: chosen.hud_outputs.countdown.picture,
            body: chosen.body,
            samus_turn: Some(&mut selected.player.report),
        };
        let sprite_work = ridley_picture::SpriteWork::new(work, &mut selected.enemies);
        let sprites = self.assemble_play_picture(sprite_work, &chosen.hud_state, picture)?;
        Ok(DrawnRoom {
            room: RoomTurnDrawn {
                selected,
                sprites,
                camera: chosen.camera,
                hud_state: chosen.hud_state,
                hud_outputs: chosen.hud_outputs,
                finish: ActorsFinish {
                    quake: chosen.quake,
                    shaken: chosen.shaken,
                    shaft_update,
                },
                reach: chosen.reach,
            },
            doors: chosen.doors,
        })
    }

    fn commit_room(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
        DrawnRoom { room, doors }: DrawnRoom,
        staged: StagedRoom<'_>,
    ) -> Result<CommittedRoom, Fault> {
        let mut player = self.samus;
        work.turn.inputs.commit_player_draw(
            &mut player,
            room.selected.movement,
            &room.selected.player.report,
        )?;
        let parts = doors.into_parts().map_err(Fault::UnansweredRoomLoad)?;
        let effects = self.room_effects(staged.hearing, &room)?;
        if let Some(pending) = staged.uploads {
            work.room_video.video.batch.queue_samus_tiles(pending);
        }
        let view = ::camera::ViewPosition(room.camera.position());
        self.prepare_play_picture(work, view, room.finish.shaken.front);
        let selected = &room.selected;
        self.samus = player;
        self.station.cover(selected.pad_cover);
        self.camera = room.camera;
        self.passage.carry_doors(parts.doors);
        self.palette = parts.scene.palettes;
        let settled = self.settle_room(work, room, staged.clock_picture)?;
        self.finish_room_frame(work, parts.report.finishing, staged.random);
        Ok(settled.committed(parts.report, effects))
    }

    fn room_effects(
        &mut self,
        RoomHearing { sound, admitted }: RoomHearing<'_>,
        room: &RoomTurnDrawn,
    ) -> Result<RoomEffects, Fault> {
        let effects = frame::ordinary_effects(
            sound,
            frame::OrdinaryEffects {
                admitted,
                samus: &room.selected.player.report,
                warning: room.selected.health.warning_sound,
                hud: &room.hud_outputs,
            },
        )?;
        self.sender = effects.sender.into_state();
        Ok(RoomEffects {
            offers: effects.offers,
            writes: effects.writes,
        })
    }

    fn settle_room(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
        room: RoomTurnDrawn,
        clock_picture: Option<Vec<crate::exact::encode::sprites::ClockSprite>>,
    ) -> Result<SettledRoom, Fault> {
        let RoomTurnDrawn {
            mut selected,
            sprites,
            hud_state,
            hud_outputs,
            finish,
            reach,
            ..
        } = room;
        let timing = work.turn.passing.timing;
        let display = work.sinks.display;
        self.prepare_room_palette(work.room_video, timing, display);
        self.health = selected.health.state;
        self.record_warning_progress(work.progress, selected.enemies.warning.as_ref())?;
        self.hud = hud_state;
        work.room_video
            .install_clock(clock_picture, timing.publishes);
        let shaken = finish.shaken;
        self.finish_room_actors(work, &mut selected.enemies, finish);
        Ok(SettledRoom {
            selected,
            sprites,
            hud_outputs,
            shaken,
            reach,
        })
    }

    fn prepare_ordinary_candidate(
        &self,
        candidates: OrdinaryCandidates,
        content: &Content,
    ) -> Result<PreparedCandidate, Fault> {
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
        samus_picture::publish_suit_colours(
            &player.report,
            self.passage.room.owner_sets(content)?,
            &mut palette,
        )?;
        let candidate = frame::OrdinaryCandidate {
            movement: player.report.samus,
            player,
            pad_cover: self.station.pad_cover,
            enemies,
            health,
            palette,
        };
        Ok(PreparedCandidate {
            candidate,
            random,
            uploads,
        })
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

    fn finish_room_actors(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
        enemies: &mut station::Enemies,
        ActorsFinish {
            quake,
            shaken,
            shaft_update,
        }: ActorsFinish,
    ) {
        let timing = work.turn.passing.timing;
        let display = work.sinks.display;
        if let Some(update) = shaft_update {
            self.passage.room.entry.apply_rotation(&update, timing);
        }
        self.station.ran(enemies);
        let back = self.prepare_back_scroll(work.room_video, Some(shaken));
        display.stage(|| work.room_video.back_scroll(back, timing.publishes));
        self.quake = quake;
    }

    fn finish_room_frame(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
        finishing: rooms::doors::Finishing,
        random: shared_random::RandomSequence,
    ) {
        let timing = work.turn.passing.timing;
        let shaft_publication = self.station.escape_shaft.as_ref().map(|_| timing.publishes);
        work.clock
            .advance(finishing.after_shaft_publication(shaft_publication), random);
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

    const fn is_elevator_locked(&self) -> bool {
        self.elevator_lock().is_locked()
    }

    const fn room_player_admission(&self) -> play::RoomPlayerAdmission {
        play::RoomPlayerAdmission {
            lock: self.elevator_lock().room_lock(),
            pad: self.station.pad_cover.pad_hold(),
        }
    }

    fn owner_inputs(&self, clock: frame::State, timing: passage::Timing) -> station::OwnerInputs {
        station::OwnerInputs {
            random: clock.drawn(timing),
            palette: self.palette.clone(),
        }
    }

    fn run_room_turn(
        &self,
        work: &frame::RoomTurnFrame<'_>,
        sound: &mut play::RoomSound,
        contacts: Option<contacts::Visit<'_, '_, '_>>,
    ) -> Result<OrdinaryCandidates, Fault> {
        let Frame {
            inputs, passing, ..
        } = work.turn;
        let admission = self.room_player_admission();
        let population = station::Population::of_room(self, work);
        let moving = samus::MovingPlayer {
            state: self,
            inputs,
            content: work.content,
            rules: work.rules,
        };
        let turn = contacts::schedule(
            contacts,
            contacts::Turn {
                admission,
                population,
                inputs: self.owner_inputs(*work.clock, passing.timing),
                sound,
            },
            |encounter, batch| moving.turn(encounter, batch),
        )?;
        let enemies = station::Enemies::from_turn(turn.population, self.quake);
        let player =
            samus::RoomTurn::from_admission(turn.player, self.samus, admission, passing.timing);
        let health = self.health_frame(turn.encounter.hit, work.rules);
        Ok(OrdinaryCandidates {
            player,
            enemies,
            health,
            inputs: turn.inputs,
        })
    }

    fn late_shaft_turn(
        &self,
        candidate: &mut frame::OrdinaryCandidate,
        start_slowdown: player::appearance::ClipSlowdown,
        content: &Content,
    ) -> Result<Option<actors::shaft::rotation::ElevatorLock>, Fault> {
        let enemies = &mut candidate.enemies;
        let Some(shaft) = &mut enemies.shaft else {
            return Ok(None);
        };
        let track = content.shaft_track.as_ref().ok_or(Fault::Escape)?;
        let start = enemies.shaft_actors.and_then(|turn| turn.start_rotation);
        let late = play::late_room_reach(&self.samus.movement, candidate.movement);
        let Some(lock) = shaft.late_turn(start, track, &late) else {
            return Ok(None);
        };
        let clip = match lock.animation {
            actors::shaft::rotation::ElevatorAnimation::StartStanding => {
                player::appearance::StandingClip::Starts { start_slowdown }
            }
            actors::shaft::rotation::ElevatorAnimation::Preserve => {
                player::appearance::StandingClip::Keeps
            }
        };
        let reach = player::appearance::ElevatorReach {
            side: lock.standing,
            clip,
        };
        let samus = &mut candidate.player.report;
        samus
            .reach_elevator(
                &mut candidate.movement,
                reach,
                &content.appearance.content(),
            )
            .map_err(missing_clip)?;
        Ok(Some(lock))
    }

    fn pass(&mut self, mut work: frame::RoomTurnFrame<'_>) -> Result<Outputs, Fault> {
        let candidates = self.passage_population(&work)?;
        let drawn = self.draw_passage(&work, candidates)?;
        let ShownPassage {
            ready,
            mut turn,
            effects,
            clock_picture,
            out_of_play,
        } = self.show_passage(&mut work, drawn)?;
        let placed = self.place_passage(&mut work, &mut turn, ready)?;
        let end = PassageEnd {
            exports: turn.exports,
            owners: turn.owners,
            clock_picture,
            out_of_play,
        };
        let report = self.settle_passage(&mut work, end)?;
        Ok(Outputs {
            effects: effects.offers,
            effect_writes: effects.writes,
            station: station::Report {
                shaft_overlay_placement: placed.shaft_overlay_placement,
                ridley_placed: placed.ridley_placed,
                ..station::Report::from_enemies(turn.enemies)
            },
            ..Outputs::quiet(report)
        })
    }

    fn draw_passage(
        &self,
        work: &frame::RoomTurnFrame<'_>,
        candidates: PassageCandidates,
    ) -> Result<PassageDrawn, Fault> {
        let PassageCandidates {
            sounds,
            exports,
            enemies,
            inputs: mut owners,
        } = candidates;
        shared_random::advance_random_by(&mut owners.random, exports.report.population_draws);
        let visit = play::passage_jump_history(
            &self.passage.doors,
            work.turn.passing.timing.work_begun,
            &exports.report,
        );
        let draw = self.passage_samples(work, visit, &exports)?;
        Ok(PassageDrawn {
            turn: PassageTurn {
                owners,
                exports,
                enemies,
            },
            heard: PassageHeard { sounds, visit },
            draw,
        })
    }

    fn show_passage(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
        PassageDrawn {
            mut turn,
            heard,
            draw,
        }: PassageDrawn,
    ) -> Result<ShownPassage, Fault> {
        let countdown = self.hud.countdown.passage_picture(draw.hud.doors_draw);
        let ready = self.load_passage(&mut turn, work)?;
        let destination = ready
            .as_ref()
            .map(passage::PassageArrival::room)
            .unwrap_or(&self.passage.room);
        let sets = destination.owner_sets(work.content)?;
        let clock_picture = work.room_video.draw_clock(work.content, countdown, sets)?;
        self.prepare_passage_shaft(
            shaft::composition::ShaftWork {
                sets,
                room_video: work.room_video,
                sink: work.sinks.shaft,
                enemies: &mut turn.enemies,
                content: work.content,
            },
            draw.drawn.movement,
            samus_picture::DrawFrame::new(turn.exports.scene.camera, work.turn.inputs),
        )?;
        let effects = self.hear_passage(work, &turn, heard)?;
        self.station.cover(draw.pad);
        self.samus.drawn_in_passage(&draw.drawn);
        Ok(ShownPassage {
            ready,
            turn,
            effects,
            clock_picture,
            out_of_play: draw.hud,
        })
    }

    fn hear_passage(
        &mut self,
        work: &frame::RoomTurnFrame<'_>,
        turn: &PassageTurn,
        PassageHeard { sounds, visit }: PassageHeard,
    ) -> Result<RoomEffects, Fault> {
        let effects = self.passage_effects(frame::PassageEffects {
            inputs: work.turn.inputs,
            content: work.content,
            admitted: &work.turn.passing.admitted,
            room: &turn.exports.report,
            visit,
            actors: sounds,
        })?;
        self.sender = effects.sender.into_state();
        Ok(RoomEffects {
            offers: effects.offers,
            writes: effects.writes,
        })
    }

    fn place_passage(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
        turn: &mut PassageTurn,
        ready: Option<passage::PassageArrival>,
    ) -> Result<PlacedPassage, Fault> {
        let taken = self.present_passage(PassagePresentation {
            room_video: work.room_video,
            ready,
            content: work.content,
            owners: &mut turn.owners,
            exports: &mut turn.exports,
            passing: work.turn.passing,
            sinks: work.sinks,
        })?;
        Self::queue_ridley_ribs(work.room_video, &turn.enemies, work.content)?;
        let ridley_placed = taken
            .as_ref()
            .and_then(|placed| placed.placed.ridley.clone());
        self.quake = self.passage_quake(
            QuakeTurn {
                quake: turn.enemies.quake,
                loaded: taken.as_ref(),
                ridley: ridley_placed.as_ref(),
            },
            work.content,
            work.rules,
        );
        let shaft_overlay_placement = taken
            .as_ref()
            .and_then(|placed| placed.placed.shaft_placement)
            .map(|placement| placement.upload);
        self.station.passed(&mut turn.enemies, taken);
        Ok(PlacedPassage {
            ridley_placed,
            shaft_overlay_placement,
        })
    }

    fn settle_passage(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
        PassageEnd {
            exports,
            owners,
            clock_picture,
            out_of_play,
        }: PassageEnd,
    ) -> Result<rooms::doors::Report, Fault> {
        let StepParts { doors, report, .. } =
            exports.into_parts().map_err(Fault::UnansweredRoomLoad)?;
        let passing = work.turn.passing;
        let room_video = &mut *work.room_video;
        let leads = ::camera::LeadChanges::after_passage(
            report.load,
            work.turn.inputs.camera_frame.lead_set,
        );
        self.camera = self.camera.change_lead(leads);
        self.palette = owners.palette;
        self.prepare_room_palette(room_video, passing.timing, work.sinks.display);
        work.clock.advance(report.finishing, owners.random);
        room_video.install_clock(clock_picture, passing.timing.publishes);
        let _ = self.hud.out_of_play(&out_of_play);
        self.finish_passage(doors, &report);
        Ok(report)
    }

    fn present_passage(
        &mut self,
        PassagePresentation {
            room_video,
            ready,
            content,
            owners,
            exports,
            passing,
            sinks,
        }: PassagePresentation<'_>,
    ) -> Result<Option<passage::Taken>, Fault> {
        self.apply_passage_view(
            room_video,
            content,
            room_bg1::PassageView {
                exports,
                timing: passing.timing,
                sinks,
            },
        );
        self.publish_passage(
            passage::PassageHandoff {
                room_video,
                video: PassageVideo {
                    shaft_background: passing.admitted.shaft_background,
                    enemy_tiles: passing.admitted.enemy_tiles,
                    display: sinks.display,
                },
                content,
                owners,
            },
            ready,
        )
    }

    fn passage_samples(
        &self,
        work: &frame::RoomTurnFrame<'_>,
        visit: play::JumpHistoryVisit,
        exports: &Exports,
    ) -> Result<PassageDraw, Fault> {
        let mut drawn = play::passage_player(self.samus, exports);
        work.turn.inputs.commit_passage_draw(&mut drawn, visit)?;
        let pad = play::passage_pad(&exports.report, self.station.pad_cover, |_| {
            self.station.pad(
                &mut drawn.movement,
                &work.rules.ceres,
                &work.content.pad_program,
            )
        });
        let hud = hud::out_of_play(&exports.report);
        Ok(PassageDraw { drawn, pad, hud })
    }

    const fn population_cut<
        PopulationTurn,
        ExportTurn,
        A: FnOnce(play::PopulationOffer, &mut station::OwnerInputs) -> PopulationTurn,
        E: FnOnce(
            &rooms::doors::Doors,
            rooms::doors::PassageWork,
            &mut station::OwnerInputs,
        ) -> ExportTurn,
    >(
        &self,
        timing: passage::Timing,
        population: A,
        export: E,
    ) -> play::PassageCut<'_, A, E> {
        play::PassageCut {
            doors: &self.passage.doors,
            work: timing.work_begun,
            fade: timing.work_done,
            start: self.samus.movement.position,
            population,
            export,
        }
    }

    fn passage_population(
        &self,
        work: &frame::RoomTurnFrame<'_>,
    ) -> Result<PassageCandidates, Fault> {
        let passing = work.turn.passing;
        let turn = self
            .population_cut(
                passing.timing,
                |offer, owners| station::Population::of_room(self, work).turn(offer, owners),
                |doors, fade, owners| {
                    passage::ExportTurn {
                        state: self,
                        passing,
                        content: work.content,
                        rules: work.rules,
                    }
                    .export(doors, fade, owners)
                },
            )
            .run(self.owner_inputs(*work.clock, passing.timing))
            .map_err(passage_fault)?;
        Ok(PassageCandidates {
            sounds: turn.sounds,
            exports: turn.export,
            enemies: station::Enemies::from_turn(turn.population, self.quake),
            inputs: turn.inputs,
        })
    }

    fn passage_quake(
        &mut self,
        QuakeTurn {
            mut quake,
            loaded,
            ridley,
        }: QuakeTurn<'_>,
        content: &Content,
        rules: &Rules,
    ) -> effects::quake::State {
        if loaded.is_some() {
            quake::stop(&mut quake);
        }
        if let Some(placing) = ridley {
            self.meet_the_boss(placing, content, rules);
            let actors::bosses::ridley::Shake::Stop = placing.shake;
            quake::stop(&mut quake);
        }
        quake
    }
}

struct PassageTurn {
    owners: station::OwnerInputs,
    exports: Exports,
    enemies: station::Enemies,
}

struct PassageHeard {
    sounds: sound::PopulationSoundOffers,
    visit: play::JumpHistoryVisit,
}

struct PassageDrawn {
    turn: PassageTurn,
    heard: PassageHeard,
    draw: PassageDraw,
}

struct ShownPassage {
    ready: Option<passage::PassageArrival>,
    turn: PassageTurn,
    effects: RoomEffects,
    clock_picture: Option<Vec<crate::exact::encode::sprites::ClockSprite>>,
    out_of_play: ::hud::PassageInputs,
}

struct PlacedPassage {
    ridley_placed: Option<RidleyPlacing>,
    shaft_overlay_placement: Option<actors::shaft::overlay::OverlaySpriteUpload>,
}

struct PassageEnd {
    exports: Exports,
    owners: station::OwnerInputs,
    clock_picture: Option<Vec<crate::exact::encode::sprites::ClockSprite>>,
    out_of_play: ::hud::PassageInputs,
}

struct PassagePresentation<'a> {
    room_video: &'a mut RoomVideo,
    ready: Option<passage::PassageArrival>,
    content: &'a Content,
    owners: &'a mut station::OwnerInputs,
    exports: &'a mut Exports,
    passing: &'a Passing,
    sinks: PictureSinks,
}

struct QuakeTurn<'a> {
    quake: effects::quake::State,
    loaded: Option<&'a passage::Taken>,
    ridley: Option<&'a RidleyPlacing>,
}

#[cfg(test)]
pub(super) mod tests;

const fn missing_clip(
    player::appearance::MissingClip(figure): player::appearance::MissingClip,
) -> Fault {
    Fault::Player(player::Unplayed::Clip(figure))
}

const fn passage_fault(refusal: play::PassageRefusal<Fault, Fault>) -> Fault {
    match refusal {
        play::PassageRefusal::Population(fault) | play::PassageRefusal::Export(fault) => fault,
    }
}
