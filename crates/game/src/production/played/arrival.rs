use super::passage::Passing;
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

    const fn settle(&mut self, arrival: ArrivalState) {
        self.arrival = arrival;
    }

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
    pub const fn is_preparing(&self) -> bool {
        matches!(self.room_preparation(), types::RoomPreparation::Preparing)
    }

    pub(super) fn prepare_frame(
        &mut self,
        frame: &mut frame::State,
        passing: &Passing,
        finishing: Finishing,
    ) {
        let random = if passing.timing.work_begun.has_begun() && self.preparation == Begun::Not {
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
        frame: &mut frame::RoomTurnFrame<'_>,
    ) -> Result<Outputs, Fault> {
        let passing = frame.turn.passing;
        let display = frame.sinks.display;
        let mut arrival = self.arrival.arrival;
        let report = self.arrival_report(&mut arrival, frame)?;
        let status_bar_up = report.as_ref().and_then(|hud| hud.status_bar_up.as_ref());
        let opening = status_bar_up
            .map(|_| self.new_file_hud(frame))
            .transpose()?;
        if report.iter().any(|update| update.arrival.is_some())
            && arrival.status_bar != StatusBarWait::Up
        {
            return Err(Fault::HudStartup);
        }
        self.publish_arrival_video(frame, opening.as_ref())?;
        self.arrival.settle(arrival);
        if let Some(up) = status_bar_up {
            self.palette.target.clone_from(&up.goal);
        }
        let upper_row = opening.map(|visible| self.show_opening(visible));
        if let Some(arrived) = report.and_then(|passage| passage.arrival) {
            self.place_arrival(arrived, frame.rules);
            self.prepare_room_palette(frame.room_video, passing.timing, display);
        }
        let doors = rooms::doors::Report {
            finishing: passing.timing.work_done.finishing(),
            ..rooms::doors::Report::play()
        };
        self.arrival
            .prepare_frame(frame.clock, passing, doors.finishing);
        Ok(Outputs {
            opening_hud: upper_row,
            ..Outputs::quiet(doors)
        })
    }

    fn publish_arrival_video(
        &self,
        frame: &mut frame::RoomTurnFrame<'_>,
        opening: Option<&hud::NewFileHud>,
    ) -> Result<(), Fault> {
        let passing = frame.turn.passing;
        let display = frame.sinks.display;
        self.prepare_graphics(
            frame.room_video,
            GraphicsCut {
                readiness: passing.admitted.start,
                work: passing.timing.work_done,
                display,
            },
            frame.content,
        )?;
        if let Some(active) = opening {
            frame.room_video.opening_hud(active, display)?;
        }
        frame
            .room_video
            .video
            .publish_oam(passing.timing.publishes, display)
            .map_err(Fault::Sprites)
    }

    fn arrival_report(
        &self,
        arrival: &mut ArrivalState,
        frame: &frame::RoomTurnFrame<'_>,
    ) -> Result<Option<scenes::arrival::ArrivalReport>, Fault> {
        let passing = frame.turn.passing;
        let content = frame.content;
        let news = news(passing.admitted.start);
        if !passing.timing.work_done.is_ready() && news != types::Set::default() {
            return Err(Fault::ArrivalNews);
        }
        let report = if passing.timing.work_done.is_ready() {
            Some(
                Self::arrival_scene(frame.progress, content, &self.palette.target, frame.rules)
                    .step(arrival, news, self.passage.room.owner_sets(content)?),
            )
        } else {
            None
        };
        Ok(report)
    }

    const fn show_opening(&mut self, visible: hud::NewFileHud) -> hud::UpperRow {
        let state = visible.state;
        self.hud = hud::HudState {
            explored: self.hud.explored,
            ..state
        };
        visible.upper_row
    }

    fn place_arrival(&mut self, arrived: scenes::arrival::Arrival, rules: &Rules) {
        self.samus.movement.arrive(
            types::Pair {
                x: types::fixed(arrived.place.x, 0),
                y: types::fixed(arrived.place.y, 0),
            },
            arrived.facing,
        );
        self.station
            .cover(PadAndCover::arrival(arrived.place, &rules.ceres).pad_cover);
        self.palette.show(arrived.colours);
    }

    fn new_file_hud(&self, frame: &frame::RoomTurnFrame<'_>) -> Result<hud::NewFileHud, Fault> {
        let content = frame.content;
        let &super::OpeningHudArt {
            frame: opening,
            preview,
        } = content.opening_hud.as_ref().ok_or(Fault::HudStartup)?;
        Ok(hud::HudState::new_file(
            hud::HudLook {
                rules: &frame.rules.hud,
                pictures: &content.hud,
            },
            hud::OpeningHud {
                opening,
                preview,
                frame: frame.clock.count,
            },
            self.health.energy.whole,
            &frame.progress.inventory.supplies,
        ))
    }

    pub(super) fn after_play(
        &mut self,
        work: &mut frame::RoomTurnFrame<'_>,
    ) -> Result<Option<Mode>, Fault> {
        let timing = work.turn.passing.timing;
        let display = work.sinks.display;
        let progress: &Progress = work.progress;
        let content = work.content;
        let rules = work.rules;
        if self.arrival.arrival.stage != ArrivalStage::FadingIn {
            return Ok(None);
        }
        let mut arrival = self.arrival.arrival;
        let report = Self::arrival_scene(progress, content, &self.palette.target, rules).step(
            &mut arrival,
            types::Set::default(),
            self.passage.room.owner_sets(content)?,
        );
        let mode = scene_mode::arrival_mode(report.stage)?;
        crate::exact::encode::light::carry_room_publication(
            work.room_video,
            report.brightness,
            timing.publishes,
        );
        crate::exact::encode::light::write_for_display(
            &mut work.room_video.video,
            report.brightness,
            timing.publishes,
            display,
        );
        self.arrival.settle(arrival);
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
            suit: content.loader.samus.suits[suit],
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
            (Readiness::StandardBackground, _) => standard_background(room_video, content, display),
            (Readiness::StandardObjectsFinished, _) => {
                standard_objects_finished(room_video, content, display)
            }
            (Readiness::BeamGraphics, rooms::doors::PassageWork::Ready) => {
                beam_graphics(room_video, content, display)
            }
            (Readiness::RoomEffects, _) => room_video
                .prepare_enemy_tiles(content.rooms.world.enemy_sheets())
                .map_err(|_| Fault::ArrivalGraphics),
            (Readiness::EnemyGraphics, rooms::doors::PassageWork::Ready) => {
                enemy_graphics(room_video, display)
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
        if self.station.has_shaft_overlay() {
            let overlay = &content
                .graphics
                .as_ref()
                .ok_or(Fault::ArrivalGraphics)?
                .shaft
                .overlay;
            room_video
                .queue_objects(ObjectUpload::ShaftOverlay, overlay)
                .map_err(|_| Fault::ArrivalGraphics)?;
            let _ = room_video.publish_room(None, display)?;
        }
        Ok(())
    }
}

fn reset_arrival_sprites(room_video: &mut RoomVideo) {
    room_video.video.park_first_sprite();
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
    let pair = |types::Pair { x, y }| types::Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    };
    Start {
        place: pair(place.samus),
        view: pair(place.view),
        station: types::StationId(place.key.number),
        own: start.samus_row,
    }
}

#[cfg(test)]
mod tests;

fn standard_graphics(content: &Content) -> Result<&data::assets::landing_site::Graphics, Fault> {
    content
        .graphics
        .as_ref()
        .map(|graphics| &graphics.standard)
        .ok_or(Fault::ArrivalGraphics)
}

fn standard_background(
    room_video: &mut RoomVideo,
    content: &Content,
    display: super::RoomDisplay,
) -> Result<(), Fault> {
    let graphics = standard_graphics(content)?;
    room_video
        .prepare_display_graphics(graphics, display)
        .map_err(|_| Fault::ArrivalGraphics)?;
    display.stage(|| reset_arrival_sprites(room_video));
    Ok(())
}

fn standard_objects_finished(
    room_video: &mut RoomVideo,
    content: &Content,
    display: super::RoomDisplay,
) -> Result<(), Fault> {
    let graphics = standard_graphics(content)?;
    room_video
        .finish_display_objects(&graphics.sprites, display)
        .map_err(|_| Fault::ArrivalGraphics)
}

fn beam_graphics(
    room_video: &mut RoomVideo,
    content: &Content,
    display: super::RoomDisplay,
) -> Result<(), Fault> {
    let beam = content
        .graphics
        .as_ref()
        .map(|graphics| &graphics.beam)
        .ok_or(Fault::ArrivalGraphics)?;
    room_video
        .queue_objects(ObjectUpload::Beam, beam)
        .map_err(|_| Fault::ArrivalGraphics)?;
    let _ = room_video.publish_room(None, display)?;
    Ok(())
}

fn enemy_graphics(room_video: &mut RoomVideo, display: super::RoomDisplay) -> Result<(), Fault> {
    room_video
        .queue_enemy_tiles()
        .map_err(|_| Fault::ArrivalGraphics)?;
    let _ = room_video.publish_room(None, display)?;
    Ok(())
}
