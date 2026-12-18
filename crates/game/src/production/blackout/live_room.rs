use super::{
    BlackoutPhase, BlackoutState, Countdown, Fault, Health, LockedHud, OrdinaryHudInputs, Owners,
    Part, Publication, Reach, Request, RoomPass, RoomWork, ShaftStage, State, Surroundings,
    TimerActivity, TimerCentiseconds, WorkPass, picture, save_files,
};
use crate::production::played::{self, front_end};
use actors::ceres::ElevatorLock;
use render::light::{Level, ScreenLight};
use scenes::blackout::{
    BlackoutPicture, BlackoutTimer, FinishedPasses, StatusBarFrames, TimerSprite,
};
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
        room: &mut played::State,
        reach: ElevatorLock,
        cut: ReachCut,
        (ordinary, language): (OrdinaryHudInputs, Language),
    ) -> Result<Self, Fault> {
        let Countdown::Begun(timer) = room.hud.countdown else {
            return Err(Fault::Timer);
        };
        let time = TimerCentiseconds(timer.time_left.hundredths());
        let light = room_light(room)?;
        let mut live = Self {
            scene: BlackoutState {
                phase: BlackoutPhase::Shaft,
                light,
                published: BlackoutPicture {
                    light,
                    timer_sprites: sprites(&room.clock_picture.published),
                    colours: picture::colours(&room.room_video.video.memory.cgram)?,
                },
                pass: WorkPass::Finished,
                timer: BlackoutTimer {
                    activity: TimerActivity::Active,
                    time,
                },
                shaft: ShaftStage::Rotating,
                finished: cut.finished_before_work,
                status_bar_frames: cut.status_bar_before_work,
            },
            standing: None,
            ordinary,
            language,
        };
        let mut scene = live.scene.clone();
        let requests =
            scenes::blackout::advance(&mut scene, live.begin(room, Reach::Reached(time)));
        if !matches!(
            requests.as_slice(),
            [
                Request::RoomPass(RoomPass {
                    work: RoomWork::Ordinary,
                    ..
                }),
                Request::StandAndLock
            ]
        ) || !matches!(scene.phase, BlackoutPhase::Hold(wait) if wait.get() == reach.hold)
        {
            return Err(Fault::State);
        }
        publish(&mut scene, room, cut.publication)?;
        live.scene = scene;
        Ok(live)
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
        room: &mut played::State,
        standing: super::StandingFrame,
        publication: Publication,
    ) -> Result<Option<ReadyForBlank>, Fault> {
        let mut scene = self.scene.clone();
        let requests = scenes::blackout::advance(&mut scene, self.begin(room, Reach::NotReached));
        if !matches!(
            requests.as_slice(),
            [Request::RoomPass(RoomPass {
                work: RoomWork::Locked(_),
                ..
            })]
        ) {
            return Err(Fault::State);
        }
        publish(&mut scene, room, publication)?;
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
        room: &mut played::State,
        cartridge: front_end::Cartridge,
        hud: LockedHud,
    ) -> Result<State, TransferFault> {
        if !self.awaits_blank() || self.standing.is_none() {
            return Err(TransferFault::Phase);
        }
        let location = (room.passage.room.area, room.passage.station);
        let (files, capture) = cartridge
            .into_shaft_save(room, location)
            .map_err(TransferFault::Cartridge)?;
        Ok(State {
            owners: Owners {
                scene: self.scene,
                countdown: Countdown::Dormant,
                files: save_files::State::new(files),
                run: capture.run,
                live_map: capture.live_map,
                location: capture.location,
                health: room.health,
                random: room.frame.random,
            },
            video: std::mem::take(&mut room.room_video.video),
            platform: room.room_video.pending_platform(),
            hud: Some(hud),
        })
    }
}

impl LiveRoom {
    fn begin(&self, room: &played::State, reach: Reach) -> Part {
        Part::Begin(Surroundings {
            reach,
            timer_sprites: sprites(&room.clock_picture.prepared),
            health: Health {
                energy: room.health.energy.whole,
            },
            supplies: room.progress.inventory.supplies,
            ordinary_hud: self.ordinary.clone(),
            language: self.language,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferFault {
    Phase,
    Cartridge(front_end::Fault),
}

fn room_light(room: &played::State) -> Result<ScreenLight, Fault> {
    Some(room.arrival.arrival.brightness)
        .filter(|light| matches!(light, ScreenLight::Lit(level) if *level != Level::BLACK))
        .ok_or(Fault::Picture)
}

fn sprites(entries: &[[u8; 5]]) -> Vec<TimerSprite> {
    entries
        .iter()
        .map(|&[_, _, tile, attributes, _]| TimerSprite(u16::from_le_bytes([tile, attributes])))
        .collect()
}

fn publish(
    scene: &mut BlackoutState,
    room: &mut played::State,
    publication: Publication,
) -> Result<(), Fault> {
    if publication.requested() {
        let colours = picture::colours(&room.room_video.video.memory.cgram)?;
        scenes::blackout::advance(scene, Part::Published(Box::new(colours)));
        if !matches!(scene.pass, WorkPass::Finished)
            || scene.published.timer_sprites != sprites(&room.clock_picture.published)
        {
            return Err(Fault::Picture);
        }
    }
    if (scene.finished.0, scene.status_bar_frames.0)
        != (room.frame.finished_frames, room.frame.count.0)
    {
        return Err(Fault::State);
    }
    let video = &mut room.room_video.video;
    crate::exact::light::write(&mut video.batch.registers, scene.light);
    if publication.requested() {
        crate::exact::light::write(&mut video.committed, scene.published.light);
    }
    Ok(())
}

impl played::State {
    pub fn advance_blackout(
        &mut self,
        standing: super::StandingFrame,
        publication: Publication,
    ) -> Result<Option<ReadyForBlank>, Fault> {
        let mut scene = self.blackout.take().ok_or(Fault::State)?;
        let result = scene.worked(self, standing, publication);
        self.blackout = Some(scene);
        result
    }
}
