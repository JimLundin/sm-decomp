//! Her arrival at Ceres as a new game begins: the dark wait while the start is made ready, the
//! frame she arrives, and the fade in up to play.
//!
//! While the start is made ready nothing of play runs: the game's one frame of work runs the
//! whole preparation, drawing the random number as it begins, and the platform's lag says which
//! of its frames finish. On the frame it is ready she arrives at the top of the shaft facing the
//! screen, the elevator's pad is placed under her, the screen takes its colours and the mini-map
//! shows; no frame of play runs on it. Each frame of the fade in is a frame of play, and the
//! fade takes its step after it.

use super::passage::Passing;
use super::{Content, Fault, Outputs, Rules, frame};
use boss_ceres_ridley::PadAndCover;
use screens_arrival::{LoadingNews, Start, SuitColours};
use types::arrival::{ArrivalStage, ArrivalState, StatusBarWait};
use world_doors::Finishing;

/// The arrival, carried frame to frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// The arrival's own State: its stage, the screen's brightness, the fade's count and the
    /// status bar's wait.
    pub arrival: ArrivalState,
    /// Whether the preparation's frame of work has begun.
    pub preparation: Begun,
}

/// Whether a new game's start is made ready this frame (the start's loading's, with the
/// platform's lag).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    /// Not on this frame.
    NotYet,
    /// The platform reaches the sprite DMA after the standard background upload.
    StandardBackground {
        /// Accepted object bytes before the selected source read.
        accepted: u16,
    },
    /// The platform has finished the standard object upload and subsequent tilemap writes.
    StandardObjectsFinished,
    /// A requested NMI publishes the new file's beam tile strip.
    BeamGraphics,
    /// Room work has initialized the effect channels and staged the enemy tiles.
    RoomEffects,
    /// A requested NMI publishes the next prepared enemy tile chunk.
    EnemyGraphics,
    /// The starting room initializes its enemy actors.
    EnemyActors,
    /// The platform ends the first wait of the prepared room's final music service.
    FinalMusicWait,
    /// It is ready this frame.
    Ready,
}

/// Whether the one frame of work that makes the start ready has begun.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Begun {
    /// It begins as the next frame of work does.
    Not,
    /// It is under way: no other frame of work begins until the start is ready.
    UnderWay,
}

impl State {
    /// Play: the arrival is over, the picture fully up.
    pub const PLAYING: Self = Self {
        arrival: ArrivalState {
            stage: ArrivalStage::Playing,
            brightness: types::brightness::Brightness::FULLY_UP,
            count: types::arrival::FadeFrames::NONE,
            status_bar: StatusBarWait::Up,
        },
        preparation: Begun::UnderWay,
    };

    /// The arrival as the flight hands it on (`ANewGameBegins`), its preparation not begun.
    pub(super) const fn after_flight(arrival: ArrivalState) -> Self {
        Self {
            arrival,
            preparation: Begun::Not,
        }
    }

    /// Whether the start is still being made ready, so that no frame of play runs.
    #[must_use]
    pub fn preparing(&self) -> bool {
        self.arrival.stage == ArrivalStage::Preparing
    }

    /// The preparation's single frame of work draws once. Its waits can finish additional
    /// frames without drawing again.
    pub(super) fn prepare_frame(
        &mut self,
        frame: frame::State,
        begun: bool,
        finishing: Finishing,
        borrowed_random: Option<types::RandomSequence>,
    ) -> frame::State {
        let random = if begun && self.preparation == Begun::Not {
            self.preparation = Begun::UnderWay;
            frame::draw(borrowed_random.unwrap_or(frame.random))
        } else {
            frame.random
        };
        frame.after(finishing, random)
    }
}

impl super::State {
    /// A frame while the start is made ready: the random number is drawn as the preparation's
    /// frame of work begins, and the counts of finished frames follow the platform's lag. The
    /// arrival steps on each finished frame (the spec's Notation): the status bar goes up
    /// (`TheStatusBarGoesUp`) and, on the frame the start is ready, she arrives
    /// (`ArrivesAtTheTop`).
    pub(super) fn prepare(
        &mut self,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        let news = news(passing.start);
        if !passing.work_done && news != types::Set::default() {
            return Err(Fault::ArrivalNews);
        }
        let mut arrival = self.arrival.arrival;
        let report = passing.work_done.then(|| {
            Ok::<_, Fault>(screens_arrival::step(
                &mut arrival,
                news,
                &content.start,
                &suit(content, &self.progress.inventory)?,
                &types::Palette(self.palette.goal),
                rules.arrival,
            ))
        });
        let report = report.transpose()?;
        let status_bar_up = report
            .as_ref()
            .and_then(|report| report.status_bar_up.as_ref());
        let opening = status_bar_up
            .map(|_| self.new_file_status_bar(content, rules))
            .transpose()?;
        if report
            .as_ref()
            .is_some_and(|report| report.arrival.is_some())
            && arrival.status_bar != StatusBarWait::Up
        {
            return Err(Fault::HudStartup);
        }
        self.prepare_graphics(passing.start, passing.work_done, content)?;
        if let Some(opening) = &opening {
            self.room_video
                .opening_hud(opening)
                .ok_or(Fault::HudStartup)?;
        }
        if passing.publishes {
            self.room_video.video.upload_oam();
        }
        self.arrival.arrival = arrival;
        if let Some(up) = status_bar_up {
            self.palette.goal = up.goal.0;
        }
        let upper_row = opening.map(|opening| {
            self.hud.0 = opening.state;
            opening.upper_row
        });
        if let Some(arrived) = report.and_then(|report| report.arrival) {
            let samus = &mut self.samus.movement.0;
            samus.position.x = types::fixed(arrived.place.x, 0);
            samus.position.y = types::fixed(arrived.place.y, 0);
            samus.pose.facing = arrived.facing;
            self.station.pad_and_cover =
                PadAndCover::arrival(arrived.place, &rules.ceres).pad_and_cover;
            self.palette.screen = arrived.colours.0;
            self.prepare_room_palette(passing.publishes);
        }
        // The preparation's own waits for the frame's end are the frames it finishes.
        let doors = world_doors::Report {
            finishing: frame::finishing(passing.work_done),
            ..world_doors::Report::play()
        };
        self.frame = self.arrival.prepare_frame(
            self.frame,
            passing.work_begun,
            doors.finishing,
            passing.random,
        );
        Ok(Outputs {
            serviced_vram: Vec::new(),
            movement: None,
            samus_body: None,
            attached_ridley_door: None,
            sounds: Vec::new(),
            doors,
            health: None,
            hud: None,
            opening_hud: upper_row,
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
        })
    }

    /// The status bar as it goes up (interface-hud `NewFileStatusBar`, `NewFileMiniMap`), with
    /// the frame count as it stands and her fresh energy.
    ///
    /// # Errors
    /// [`Fault::HudStartup`] when the run has no opening HUD.
    fn new_file_status_bar(
        &self,
        content: &Content,
        rules: &Rules,
    ) -> Result<interface_hud::NewFileHud, Fault> {
        let (opening, preview) = content.opening_hud.as_ref().ok_or(Fault::HudStartup)?;
        let inventory = &self.progress.inventory;
        let energy = run_progress::Supply::Energy;
        Ok(interface_hud::HudState::new_file(
            &rules.hud,
            &content.hud,
            opening,
            preview,
            self.frame.count,
            interface_hud::Energy {
                now: inventory.held.0[energy].0,
                capacity: inventory.capacity.0[energy].0,
            },
        ))
    }

    /// The fade's step after a frame of play (`PictureBrightens`, then `PlayBegins`); once she
    /// plays it changes nothing.
    ///
    /// # Errors
    /// [`Fault::SuitColours`] for a suit the arrival can't read.
    pub(super) fn after_play(&mut self, content: &Content, rules: &Rules) -> Result<(), Fault> {
        if self.arrival.arrival.stage == ArrivalStage::FadingIn {
            screens_arrival::step(
                &mut self.arrival.arrival,
                types::Set::default(),
                &content.start,
                &suit(content, &self.progress.inventory)?,
                &types::Palette(self.palette.goal),
                rules.arrival,
            );
        }
        Ok(())
    }

    fn prepare_graphics(
        &mut self,
        readiness: Readiness,
        work_done: bool,
        content: &Content,
    ) -> Result<(), Fault> {
        match readiness {
            Readiness::StandardBackground { accepted } => {
                let graphics = content
                    .arrival_graphics
                    .as_ref()
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video
                    .standard_graphics(graphics, accepted)
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video.video.memory.oam.clear_first_position();
                self.room_video.video.batch.clear_high_oam();
                self.room_video.video.batch.restart_sprites();
            }
            Readiness::StandardObjectsFinished => {
                let graphics = content
                    .arrival_graphics
                    .as_ref()
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video
                    .finish_standard_objects(graphics, None)
                    .ok_or(Fault::ArrivalGraphics)?;
            }
            Readiness::BeamGraphics if work_done => {
                let (from, words) = content
                    .arrival_beam_tiles
                    .as_ref()
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video.queue_beam_tiles(*from, words);
                self.room_video.publish(None)?;
            }
            Readiness::RoomEffects => {
                self.room_video
                    .prepare_enemy_tiles()
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video.initialize_effects();
            }
            Readiness::EnemyGraphics if work_done => {
                self.room_video
                    .queue_enemy_tiles()
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video.publish(None)?;
            }
            Readiness::EnemyActors if work_done => {
                if self.station.shaft_overlay() {
                    let bytes = content
                        .arrival_overlay
                        .as_deref()
                        .ok_or(Fault::ArrivalGraphics)?;
                    self.room_video.queue_overlay_tiles(bytes);
                    self.room_video.publish(None)?;
                }
            }
            Readiness::BeamGraphics | Readiness::EnemyGraphics | Readiness::EnemyActors => {
                return Err(Fault::ArrivalGraphics);
            }
            Readiness::NotYet | Readiness::FinalMusicWait | Readiness::Ready => {}
        }
        Ok(())
    }
}

/// What the start's loading reports this frame, as the arrival reads it.
fn news(readiness: Readiness) -> types::Set<LoadingNews> {
    let mut news = types::Set::default();
    news[LoadingNews::MusicPauseBegins] = readiness == Readiness::FinalMusicWait;
    news[LoadingNews::StartReady] = readiness == Readiness::Ready;
    news
}

/// The new game's start as the arrival reads it, from the imported start.
///
/// # Errors
/// [`Fault::NewGame`] for her block's colours of more than 15 bits.
pub fn start(start: &data::assets::start::NewGame) -> Result<Start, Fault> {
    let pair = |(x, y): (u16, u16)| types::Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    };
    let own: Option<Vec<_>> = start
        .her_row
        .iter()
        .map(|colour| types::Colour::new(colour.0))
        .collect();
    Ok(Start {
        place: pair(start.her),
        view: pair(start.view),
        station: types::StationId(start.station),
        own: types::RowColours(
            own.and_then(|own| own.try_into().ok())
                .ok_or(Fault::NewGame)?,
        ),
    })
}

/// Her suit's colours as the room's loading chooses them.
///
/// # Errors
/// [`Fault::SuitColours`] for a colour of more than 15 bits or a palette short of sixteen.
fn suit(content: &Content, inventory: &run_progress::Inventory) -> Result<SuitColours, Fault> {
    let colours: Option<Vec<_>> = crate::production::room_loading::suit(&content.rooms, inventory)
        .0
        .iter()
        .map(|colour| types::Colour::new(colour.0))
        .collect();
    colours
        .and_then(|colours| colours.try_into().ok())
        .map(|colours| SuitColours(types::RowColours(colours)))
        .ok_or(Fault::SuitColours)
}

#[cfg(test)]
mod tests;
