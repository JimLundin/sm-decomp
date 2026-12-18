use super::{
    BlackoutPhase, BlackoutState, Countdown, Fault, Health, LockedHud, OrdinaryHudInputs, Owners,
    Part, Publication, Reach, RoomWork, State, TimerCentiseconds, WorkPass, picture, save_files,
};
use crate::production::played::room_video::RoomVideo;
use crate::production::played::{self, front_end};
use actors::ceres::ElevatorLock;
use flow::modes::HandOn;
use render::light::{Level, ScreenLight};
use scenes::blackout::{
    AdmissionFault, BlackoutPicture, CarriedOwners, ElevatorEntry, ElevatorReach, FinishedPasses,
    PreparedPicture, RoomOpportunity, RoomPassResult, StatusBarFrames, TimerSprite,
};
use session::progress::Progress;
use types::options::Language;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LiveRoom {
    scene: BlackoutState,
    standing: Option<super::StandingFrame>,
    ordinary: OrdinaryHudInputs,
    language: Language,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadyForBlank;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachCut {
    pub finished_before_work: FinishedPasses,
    pub status_bar_before_work: StatusBarFrames,
    pub publication: Publication,
}

impl LiveRoom {
    #[must_use]
    pub const fn scene(&self) -> &BlackoutState {
        &self.scene
    }

    #[must_use]
    pub const fn ordinary(&self) -> &OrdinaryHudInputs {
        &self.ordinary
    }

    pub fn reached(
        (room, room_video, clock): (&mut played::State, &mut RoomVideo, played::frame::State),
        handoff: &HandOn<ElevatorLock>,
        cut: ReachCut,
        (ordinary, language): (OrdinaryHudInputs, Language),
    ) -> Result<Self, Fault> {
        let Countdown::Begun(timer) = room.hud.countdown else {
            return Err(Fault::Timer);
        };
        let mut scene = ElevatorEntry {
            reach: ElevatorReach {
                hold: handoff.entry.hold,
                countdown: TimerCentiseconds(timer.time_left.hundredths()),
            },
            picture: PreparedPicture {
                timer_sprites: sprites(&room.clock_picture.prepared),
            },
            light: room.arrival.arrival.brightness,
            published: BlackoutPicture {
                light: crate::exact::light::read(&room_video.video.committed)
                    .ok_or(Fault::Picture)?,
                timer_sprites: sprites(&room.clock_picture.published),
                colours: picture::colours(&room_video.video.memory.cgram)?,
            },
            finished: cut.finished_before_work,
            status_bar_frames: cut.status_bar_before_work,
        }
        .admit()
        .map_err(|refused| match refused.fault {
            AdmissionFault::Light => Fault::Picture,
            AdmissionFault::Hold => Fault::State,
        })?;
        publish(&mut scene, (room, room_video, clock), cut.publication)?;
        Ok(Self {
            scene,
            standing: None,
            ordinary,
            language,
        })
    }

    #[must_use]
    pub const fn pending_publication(&self) -> bool {
        matches!(self.scene.pass, WorkPass::Prepared(_))
    }

    #[must_use]
    pub const fn awaits_blank(&self) -> bool {
        matches!(self.scene.phase, BlackoutPhase::AwaitBlank)
    }

    #[must_use]
    pub fn needs_final_room_work(&self) -> bool {
        self.scene.phase == BlackoutPhase::Fade
            && self.scene.light == ScreenLight::Lit(Level::BLACK.brighter())
    }

    pub fn worked(
        &mut self,
        (room, room_video, clock, progress): (
            &mut played::State,
            &mut RoomVideo,
            played::frame::State,
            &Progress,
        ),
        standing: super::StandingFrame,
        publication: Publication,
    ) -> Result<Option<ReadyForBlank>, Fault> {
        let mut scene = self.scene.clone();
        let RoomOpportunity::Pass(grant) =
            scenes::blackout::offer(&mut scene, self.owners(room, progress))
        else {
            return Err(Fault::State);
        };
        if !matches!(grant.pass().work, RoomWork::Locked(_)) {
            return Err(Fault::State);
        }
        let result = RoomPassResult {
            reach: Reach::NotReached,
            picture: PreparedPicture {
                timer_sprites: sprites(&room.clock_picture.prepared),
            },
        };
        let _ = grant.complete(result);
        publish(&mut scene, (room, room_video, clock), publication)?;
        self.scene = scene;
        self.standing = Some(standing);
        if self.awaits_blank() {
            Ok(Some(ReadyForBlank))
        } else {
            Ok(None)
        }
    }

    pub fn into_blackout(
        self,
        (room, room_video, clock, progress): (
            &mut played::State,
            &mut RoomVideo,
            played::frame::State,
            &Progress,
        ),
        cartridge: front_end::Cartridge,
        hud: LockedHud,
    ) -> Result<(State, Box<crate::state::video::Video>), TransferFault> {
        if !self.awaits_blank() || self.standing.is_none() {
            return Err(TransferFault::Phase);
        }
        let location = (room.passage.room.area, room.passage.station);
        let (files, capture) = cartridge
            .into_shaft_save((room, progress), location)
            .map_err(TransferFault::Cartridge)?;
        let state = State {
            owners: Owners {
                scene: self.scene,
                countdown: Countdown::Dormant,
                files: save_files::State::new(files),
                run: capture.run,
                live_map: capture.live_map,
                location: capture.location,
                health: room.health,
                random: clock.random,
            },
            platform: room_video.pending_platform(),
            hud: Some(hud),
        };
        Ok((state, std::mem::take(&mut room_video.video)))
    }
}

impl LiveRoom {
    fn owners(&self, room: &played::State, progress: &Progress) -> CarriedOwners {
        CarriedOwners {
            health: Health {
                energy: room.health.energy.whole,
            },
            supplies: progress.inventory.supplies,
            ordinary_hud: self.ordinary.clone(),
            language: self.language,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferFault {
    Phase,
    Cartridge(front_end::Fault),
}

fn sprites(entries: &[[u8; 5]]) -> Vec<TimerSprite> {
    entries
        .iter()
        .map(|&[_, _, tile, attributes, _]| TimerSprite(u16::from_le_bytes([tile, attributes])))
        .collect()
}

fn publish(
    scene: &mut BlackoutState,
    (room, room_video, clock): (&played::State, &mut RoomVideo, played::frame::State),
    publication: Publication,
) -> Result<(), Fault> {
    if publication.requested() {
        let colours = picture::colours(&room_video.video.memory.cgram)?;
        scenes::blackout::advance(scene, Part::Published(Box::new(colours)));
        if !matches!(scene.pass, WorkPass::Finished)
            || scene.published.timer_sprites != sprites(&room.clock_picture.published)
        {
            return Err(Fault::Picture);
        }
    }
    if (scene.finished.0, scene.status_bar_frames.0) != (clock.finished_frames, clock.count.0) {
        return Err(Fault::State);
    }
    let video = &mut room_video.video;
    crate::exact::light::write(&mut video.batch.registers, scene.light);
    if publication.requested() {
        crate::exact::light::write(&mut video.committed, scene.published.light);
    }
    Ok(())
}

impl played::State {
    pub fn publish_blackout(
        &mut self,
        (room_video, clock): (&mut RoomVideo, played::frame::State),
    ) -> Result<(), Fault> {
        let mut live = self.blackout.take().ok_or(Fault::State)?;
        let mut scene = live.scene.clone();
        let result = publish(
            &mut scene,
            (self, room_video, clock),
            Publication::Requested,
        );
        if result.is_ok() {
            live.scene = scene;
        }
        self.blackout = Some(live);
        result
    }

    pub fn advance_blackout(
        &mut self,
        (room_video, clock, progress): (&mut RoomVideo, played::frame::State, &Progress),
        standing: super::StandingFrame,
        publication: Publication,
    ) -> Result<Option<ReadyForBlank>, Fault> {
        let mut scene = self.blackout.take().ok_or(Fault::State)?;
        let result = scene.worked((self, room_video, clock, progress), standing, publication);
        self.blackout = Some(scene);
        result
    }
}
