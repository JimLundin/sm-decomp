use super::passage::Passing;
use super::{Content, Fault, Outputs, Rules, frame};
use crate::production::scene_mode;
use actors::ceres::PadAndCover;
use rooms::doors::{Finishing, PassageWork};
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};
use scenes::arrival::{LoadingNews, Start};
use serde::{Deserialize, Serialize};
use session::mode::ModeKind;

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
            brightness: render::light::ScreenLight::FULL,
            count: render::light::FadeCount::ZERO,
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
        passing: &Passing,
        finishing: Finishing,
    ) -> frame::State {
        let random = if passing.work_begun.began() && self.preparation == Begun::Not {
            self.preparation = Begun::UnderWay;
            frame::draw(passing.random.unwrap_or(frame.random))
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
        if passing.work_done != PassageWork::Ready && news != types::Set::default() {
            return Err(Fault::ArrivalNews);
        }
        let mut arrival = self.arrival.arrival;
        let report = if passing.work_done == PassageWork::Ready {
            Some(scenes::arrival::step(
                &mut arrival,
                news,
                &content.start,
                content
                    .loader
                    .her
                    .suits
                    .worn(&self.progress.inventory.items_switched_on),
                &self.palette.target,
                &content.owner_sets,
                rules.arrival,
            ))
        } else {
            None
        };
        let status_bar_up = report
            .as_ref()
            .and_then(|report| report.status_bar_up.as_ref());
        let opening = status_bar_up
            .map(|_| self.new_file_status_bar(content, rules))
            .transpose()?;
        if matches!(&report, Some(report) if report.arrival.is_some())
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
        if passing.publishes() {
            self.room_video.video.upload_oam();
        }
        self.arrival.arrival = arrival;
        if let Some(up) = status_bar_up {
            self.palette.target.0 = up.goal.0;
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
            self.palette.current.0 = arrived.colours.0;
            self.prepare_room_palette(passing.publishes);
        }
        let doors = rooms::doors::Report {
            finishing: frame::finishing(passing.work_done),
            ..rooms::doors::Report::play()
        };
        self.frame = self
            .arrival
            .prepare_frame(self.frame, passing, doors.finishing);
        Ok(Outputs {
            opening_hud: upper_row,
            ..Outputs::quiet(doors)
        })
    }

    fn new_file_status_bar(
        &self,
        content: &Content,
        rules: &Rules,
    ) -> Result<hud::NewFileHud, Fault> {
        let (opening, preview) = content.opening_hud.as_ref().ok_or(Fault::HudStartup)?;
        Ok(hud::HudState::new_file(
            hud::HudLook {
                rules: &rules.hud,
                pictures: &content.hud,
            },
            hud::OpeningHud {
                opening,
                preview,
                frame: self.frame.count,
            },
            self.health.energy.whole,
            &self.progress.inventory.supplies,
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
        let report = scenes::arrival::step(
            &mut arrival,
            types::Set::default(),
            &content.start,
            content
                .loader
                .her
                .suits
                .worn(&self.progress.inventory.items_switched_on),
            &self.palette.target,
            &content.owner_sets,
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
        work_done: PassageWork,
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
            Readiness::BeamGraphics if work_done == PassageWork::Ready => {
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
            Readiness::EnemyGraphics if work_done == PassageWork::Ready => {
                self.room_video
                    .queue_enemy_tiles()
                    .ok_or(Fault::ArrivalGraphics)?;
                self.room_video.publish(None)?;
            }
            Readiness::EnemyActors if work_done == PassageWork::Ready => {
                self.prepare_actor_graphics(content)?;
            }
            Readiness::BeamGraphics | Readiness::EnemyGraphics | Readiness::EnemyActors => {
                return Err(Fault::ArrivalGraphics);
            }
            Readiness::NotYet | Readiness::FinalMusicWait | Readiness::Ready => {}
        }
        Ok(())
    }

    fn prepare_actor_graphics(&mut self, content: &Content) -> Result<(), Fault> {
        if !self.station.shaft_overlay() {
            return Ok(());
        }
        let bytes = &content
            .graphics
            .as_deref()
            .ok_or(Fault::ArrivalGraphics)?
            .shaft
            .overlay;
        self.room_video.queue_overlay_tiles(bytes);
        self.room_video.publish(None).map(|_| ())
    }
}

fn news(readiness: Readiness) -> types::Set<LoadingNews> {
    let mut news = types::Set::default();
    news[LoadingNews::MusicPauseBegins] = readiness == Readiness::FinalMusicWait;
    news[LoadingNews::StartReady] = readiness == Readiness::Ready;
    news
}

#[must_use]
pub fn start(
    start: &data::assets::start::NewGame,
    place: &data::assets::start::StartPlace,
) -> Start {
    let pair = |(x, y): (u16, u16)| types::Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    };
    Start {
        place: pair(place.her),
        view: pair(place.view),
        station: types::StationId(place.key.number),
        own: start.her_row,
    }
}

#[cfg(test)]
mod tests;
