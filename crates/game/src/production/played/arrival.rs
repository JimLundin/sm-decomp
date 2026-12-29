use super::passage::{Passing, Timing};
use super::{Content, Fault, Outputs, Rules, frame};
use crate::exact::encode::room::shaft::ObjectUpload;
use crate::production::played::room_video::RoomVideo;
use crate::production::scene_mode;
use actors::shaft::pad::PadAndCover;
use flow::modes::Mode;
use rooms::doors::Finishing;
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};
use scenes::arrival::{ArrivalScene, LoadingNews, Start};
use serde::{Deserialize, Serialize};
use session::progress::Progress;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub arrival: ArrivalState,
    pub preparation: Begun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Readiness {
    NotYet,
    StandardBackground,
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
    pub const fn room_preparation(&self) -> types::RoomPreparation {
        self.arrival.room_preparation()
    }

    #[must_use]
    pub const fn preparing(&self) -> bool {
        matches!(self.room_preparation(), types::RoomPreparation::Preparing)
    }

    pub(super) fn prepare_frame(
        &mut self,
        frame: &mut frame::State,
        passing: &Passing,
        finishing: Finishing,
    ) {
        let random = if passing.timing.work_begun.began() && self.preparation == Begun::Not {
            self.preparation = Begun::UnderWay;
            frame::draw(frame.random)
        } else {
            frame.random
        };
        frame.advance(finishing, random);
    }
}

struct GraphicsCut {
    readiness: Readiness,
    work: rooms::doors::PassageWork,
    display: super::RoomDisplay,
}

impl super::State {
    pub(super) fn prepare(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, &mut frame::State, &Progress),
        passing: &Passing,
        (content, rules, display): (&Content, &Rules, super::RoomDisplay),
    ) -> Result<Outputs, Fault> {
        let news = news(passing.admitted.start);
        news_after_work(passing, news)?;
        let mut arrival = self.arrival.arrival;
        let report = if passing.timing.work_done.is_ready() {
            Some(
                Self::arrival_scene(progress, content, &self.palette.target, rules).step(
                    &mut arrival,
                    news,
                    &content.owner_sets,
                ),
            )
        } else {
            None
        };
        let status_bar_up = report.as_ref().and_then(|hud| hud.status_bar_up.as_ref());
        let opening = status_bar_up
            .map(|_| self.new_file_hud((*clock, progress), content, rules))
            .transpose()?;
        status_bar_ready(report.as_ref(), arrival)?;
        self.prepare_graphics(
            room_video,
            GraphicsCut {
                readiness: passing.admitted.start,
                work: passing.timing.work_done,
                display,
            },
            content,
        )?;
        if let Some(active) = &opening {
            room_video.opening_hud(active, display)?;
        }
        display.stage(|| room_video.video.publish_oam(passing.timing.publishes));
        self.arrival.arrival = arrival;
        if let Some(up) = status_bar_up {
            self.palette.target.clone_from(&up.goal);
        }
        let upper_row = opening.map(|visible| {
            let state = visible.state;
            self.hud = hud::HudState {
                explored: self.hud.explored,
                ..state
            };
            visible.upper_row
        });
        if let Some(arrived) = report.and_then(|passage| passage.arrival) {
            let samus = &mut self.samus.movement;
            samus.position = types::Pair {
                x: types::fixed(arrived.place.x, 0),
                y: types::fixed(arrived.place.y, 0),
            };
            samus.pose.facing = arrived.facing;
            self.station.pad_and_cover =
                PadAndCover::arrival(arrived.place, &rules.ceres).pad_and_cover;
            self.palette.current = arrived.colours;
            display.stage(|| self.prepare_room_palette(room_video, passing.timing));
        }
        let doors = rooms::doors::Report {
            finishing: passing.timing.work_done.finishing(),
            ..rooms::doors::Report::play()
        };
        self.arrival.prepare_frame(clock, passing, doors.finishing);
        Ok(Outputs {
            opening_hud: upper_row,
            ..Outputs::quiet(doors)
        })
    }

    fn new_file_hud(
        &self,
        (clock, progress): (frame::State, &Progress),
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
                frame: clock.count,
            },
            self.health.energy.whole,
            &progress.inventory.supplies,
        ))
    }

    pub(super) fn after_play(
        &mut self,
        (room_video, timing, display): (&mut RoomVideo, Timing, super::RoomDisplay),
        progress: &Progress,
        (content, rules): (&Content, &Rules),
    ) -> Result<Option<Mode>, Fault> {
        if self.arrival.arrival.stage != ArrivalStage::FadingIn {
            return Ok(None);
        }
        let mut arrival = self.arrival.arrival;
        let report = Self::arrival_scene(progress, content, &self.palette.target, rules).step(
            &mut arrival,
            types::Set::default(),
            &content.owner_sets,
        );
        let mode = scene_mode::arrival_mode(report.stage).map_err(|_| Fault::ArrivalHandoff)?;
        crate::exact::encode::light::carry_room_publication(
            room_video,
            report.brightness,
            timing.publishes,
        );
        display.stage(|| {
            crate::exact::encode::light::held_or_published(
                &mut room_video.video,
                report.brightness,
                timing.publishes,
            );
        });
        self.arrival.arrival = arrival;
        Ok(mode)
    }

    fn arrival_scene(
        progress: &Progress,
        content: &Content,
        goal: &render::Palette,
        rules: &Rules,
    ) -> ArrivalScene {
        let suit = types::suit::Suit::of(&progress.inventory.items_switched_on);
        ArrivalScene {
            start: content.start.clone(),
            suit: content.loader.her.suits[suit],
            goal: goal.clone(),
            rules: rules.arrival,
        }
    }

    fn prepare_graphics(
        &self,
        room_video: &mut RoomVideo,
        GraphicsCut {
            readiness,
            work,
            display,
        }: GraphicsCut,
        content: &Content,
    ) -> Result<(), Fault> {
        match (readiness, work) {
            (Readiness::StandardBackground, _) => {
                let graphics = content
                    .graphics
                    .as_ref()
                    .map(|graphics| &graphics.standard)
                    .ok_or(Fault::ArrivalGraphics)?;
                room_video
                    .prepare_display_graphics(graphics, display)
                    .ok_or(Fault::ArrivalGraphics)?;
                display.stage(|| reset_arrival_sprites(room_video));
                Ok(())
            }
            (Readiness::StandardObjectsFinished, _) => {
                let graphics = content
                    .graphics
                    .as_ref()
                    .map(|graphics| &graphics.standard)
                    .ok_or(Fault::ArrivalGraphics)?;
                room_video
                    .finish_display_objects(&graphics.sprites, display)
                    .ok_or(Fault::ArrivalGraphics)?;
                Ok(())
            }
            (Readiness::BeamGraphics, rooms::doors::PassageWork::Ready) => {
                let beam = content
                    .graphics
                    .as_ref()
                    .map(|graphics| &graphics.beam)
                    .ok_or(Fault::ArrivalGraphics)?;
                room_video
                    .queue_objects(&ObjectUpload::Beam(beam))
                    .ok_or(Fault::ArrivalGraphics)?;
                let _ = room_video.publish_room(None, display)?;
                Ok(())
            }
            (Readiness::RoomEffects, _) => {
                room_video
                    .prepare_enemy_tiles(content.rooms.world.enemy_sheets())
                    .ok_or(Fault::ArrivalGraphics)?;
                Ok(())
            }
            (Readiness::EnemyGraphics, rooms::doors::PassageWork::Ready) => {
                room_video
                    .queue_enemy_tiles()
                    .ok_or(Fault::ArrivalGraphics)?;
                let _ = room_video.publish_room(None, display)?;
                Ok(())
            }
            (Readiness::EnemyActors, rooms::doors::PassageWork::Ready) => {
                self.prepare_actor_graphics(room_video, content, display)
            }
            (
                Readiness::BeamGraphics | Readiness::EnemyGraphics | Readiness::EnemyActors,
                rooms::doors::PassageWork::Pending,
            ) => Err(Fault::ArrivalGraphics),
            (Readiness::NotYet | Readiness::FinalMusicWait | Readiness::Ready, _) => Ok(()),
        }
    }

    fn prepare_actor_graphics(
        &self,
        room_video: &mut RoomVideo,
        content: &Content,
        display: super::RoomDisplay,
    ) -> Result<(), Fault> {
        if self.station.shaft_overlay() {
            let overlay = &content
                .graphics
                .as_ref()
                .ok_or(Fault::ArrivalGraphics)?
                .shaft
                .overlay;
            room_video
                .queue_objects(&ObjectUpload::ShaftOverlay(overlay))
                .ok_or(Fault::ArrivalGraphics)?;
            let _ = room_video.publish_room(None, display)?;
        }
        Ok(())
    }
}

fn news_after_work(passing: &Passing, news: types::Set<LoadingNews>) -> Result<(), Fault> {
    if !passing.timing.work_done.is_ready() && news != types::Set::default() {
        Err(Fault::ArrivalNews)
    } else {
        Ok(())
    }
}

fn status_bar_ready(
    report: Option<&scenes::arrival::ArrivalReport>,
    arrival: ArrivalState,
) -> Result<(), Fault> {
    if report.iter().any(|update| update.arrival.is_some())
        && arrival.status_bar != StatusBarWait::Up
    {
        Err(Fault::HudStartup)
    } else {
        Ok(())
    }
}

fn reset_arrival_sprites(room_video: &mut RoomVideo) {
    room_video.video.clear_first_live_sprite_position();
    room_video.video.batch.clear_high_oam();
    room_video.video.batch.restart_sprites();
}

fn news(readiness: Readiness) -> types::Set<LoadingNews> {
    types::Set::from_fn(|event| {
        matches!(
            (readiness, event),
            (Readiness::FinalMusicWait, LoadingNews::MusicPauseBegins)
                | (Readiness::Ready, LoadingNews::StartReady)
        )
    })
}

#[must_use]
pub fn start(
    start: &data::assets::start::NewGame,
    place: &data::assets::start::StartPlace,
) -> Start {
    let pair = |(x, y)| types::Pair {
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
