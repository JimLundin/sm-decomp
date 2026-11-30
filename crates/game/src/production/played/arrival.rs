use super::passage::Passing;
use super::{Content, Fault, Outputs, Rules, frame};
use crate::production::scene_mode;
use boss_ceres_ridley::PadAndCover;
use game_mode::ModeKind;
use screens_arrival::{LoadingNews, Start, SuitColours};
use serde::{Deserialize, Serialize};
use types::arrival::{ArrivalStage, ArrivalState, StatusBarWait};
use world_doors::Finishing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub arrival: ArrivalState,
    pub preparation: Begun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    NotYet,
    StandardBackground { accepted: u16 },
    StandardObjectsFinished,
    BeamGraphics,
    RoomEffects,
    EnemyGraphics,
    EnemyActors,
    FinalMusicWait,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Begun {
    Not,
    UnderWay,
}

impl State {
    pub const PLAYING: Self = Self {
        arrival: ArrivalState {
            stage: ArrivalStage::Playing,
            brightness: types::brightness::Brightness::FULLY_UP,
            count: types::arrival::FadeFrames::NONE,
            status_bar: StatusBarWait::Up,
        },
        preparation: Begun::UnderWay,
    };

    pub(super) const fn after_flight(arrival: ArrivalState) -> Self {
        Self {
            arrival,
            preparation: Begun::Not,
        }
    }

    #[must_use]
    pub fn preparing(&self) -> bool {
        self.arrival.stage == ArrivalStage::Preparing
    }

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
                &suit(content, &self.progress.inventory),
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
            self.hud = opening.state;
            opening.upper_row
        });
        if let Some(arrived) = report.and_then(|report| report.arrival) {
            let samus = &mut self.samus.movement;
            samus.position.x = types::fixed(arrived.place.x, 0);
            samus.position.y = types::fixed(arrived.place.y, 0);
            samus.pose.facing = arrived.facing;
            self.station.pad_and_cover =
                PadAndCover::arrival(arrived.place, &rules.ceres).pad_and_cover;
            self.palette.screen = arrived.colours.0;
            self.prepare_room_palette(passing.publishes);
        }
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
            opening_hud: upper_row,
            ..Outputs::quiet(doors)
        })
    }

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
                now: self.health.energy.whole.get(),
                capacity: inventory.capacity.0[energy].0,
            },
        ))
    }

    pub(super) fn after_play(
        &mut self,
        content: &Content,
        rules: &Rules,
    ) -> Result<Option<ModeKind>, Fault> {
        if self.arrival.arrival.stage != ArrivalStage::FadingIn {
            return Ok(None);
        }
        let mut arrival = self.arrival.arrival;
        let report = screens_arrival::step(
            &mut arrival,
            types::Set::default(),
            &content.start,
            &suit(content, &self.progress.inventory),
            &types::Palette(self.palette.goal),
            rules.arrival,
        );
        let mode =
            scene_mode::arrival_mode(report.play_begins).map_err(|_| Fault::ArrivalHandoff)?;
        self.arrival.arrival = arrival;
        Ok(mode)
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
                    .graphics
                    .as_deref()
                    .map(|graphics| &graphics.standard)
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
                    .graphics
                    .as_deref()
                    .map(|graphics| &graphics.standard)
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video
                    .finish_standard_objects(&graphics.sprites)
                    .ok_or(Fault::ArrivalGraphics)?;
            }
            Readiness::BeamGraphics if work_done => {
                let (from, words) = content
                    .graphics
                    .as_deref()
                    .map(|graphics| &graphics.beam)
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
                        .graphics
                        .as_deref()
                        .map(|graphics| &graphics.shaft.overlay)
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

fn news(readiness: Readiness) -> types::Set<LoadingNews> {
    let mut news = types::Set::default();
    news[LoadingNews::MusicPauseBegins] = readiness == Readiness::FinalMusicWait;
    news[LoadingNews::StartReady] = readiness == Readiness::Ready;
    news
}

#[must_use]
pub fn start(start: &data::assets::start::NewGame) -> Start {
    let pair = |(x, y): (u16, u16)| types::Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    };
    Start {
        place: pair(start.her),
        view: pair(start.view),
        station: types::StationId(start.station),
        own: start.her_row,
    }
}

fn suit(content: &Content, inventory: &run_progress::Inventory) -> SuitColours {
    SuitColours(*crate::production::room_loading::suit(
        &content.rooms,
        inventory,
    ))
}

#[cfg(test)]
mod tests;
