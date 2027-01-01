use super::{
    BlackoutCut, BlackoutPhase, BlackoutState, Countdown, Fault, Health, LockedHud,
    OrdinaryHudInputs, Owners, PassagePublication, Reach, RoomWork, State, TimerCentiseconds,
    WorkPass,
};
use crate::production::played::room_video::RoomVideo;
use crate::production::played::save_snapshot::SaveLocation;
use crate::production::played::{self, front_end};
use actors::shaft::rotation::ElevatorLock;
use flow::modes::HandOn;
use render::light::{Level, ScreenLight};
use scenes::blackout::{
    AdmissionFault, BlackoutPicture, CarriedOwners, Counts, ElevatorEntry, ElevatorReach,
    FinishedPasses, PreparedPicture, RoomOpportunity, RoomPassResult, StatusBarFrames, TimerSprite,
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
pub enum Blank {
    Ready,
}

#[derive(Clone, Copy, Debug)]
pub struct RoomCut {
    pub finished_before_work: FinishedPasses,
    pub status_before_work: StatusBarFrames,
    pub publication: PassagePublication,
    pub display: played::RoomDisplay,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveInputs {
    pub ordinary: OrdinaryHudInputs,
    pub language: Language,
    pub published_light: Option<ScreenLight>,
}

pub struct RoomEntry<'a> {
    pub room: &'a mut played::State,
    pub room_video: &'a mut RoomVideo,
    pub clock: played::frame::State,
}

pub struct LiveWork<'a> {
    pub room: &'a mut played::State,
    pub machine: RoomMachine<'a>,
}

pub struct RoomMachine<'a> {
    pub room_video: &'a mut RoomVideo,
    pub clock: played::frame::State,
    pub progress: &'a Progress,
}

pub struct RoomScreen<'a> {
    pub room_video: &'a mut RoomVideo,
    pub clock: played::frame::State,
}

pub struct RoomDeparture<'a> {
    pub room: &'a mut played::State,
    pub room_video: &'a mut RoomVideo,
    pub progress: &'a Progress,
}

pub struct Transferred {
    pub state: State,
    pub video: Box<crate::state::video::Video>,
}

impl RoomCut {
    const fn counts(self) -> Counts {
        Counts {
            finished: self.finished_before_work,
            status_bar_frames: self.status_before_work,
        }
    }
}

impl LiveRoom {
    fn show_scene(&mut self, scene: BlackoutState) {
        self.scene = scene;
    }

    #[must_use]
    pub const fn scene(&self) -> &BlackoutState {
        &self.scene
    }

    #[must_use]
    pub const fn ordinary(&self) -> &OrdinaryHudInputs {
        &self.ordinary
    }

    pub fn reached(
        RoomEntry {
            room,
            room_video,
            clock,
        }: RoomEntry<'_>,
        handoff: &HandOn<ElevatorLock>,
        cut: RoomCut,
        LiveInputs {
            ordinary,
            language,
            published_light,
        }: LiveInputs,
    ) -> Result<Self, Fault> {
        let admitted = admit(room, room_video, handoff, published_light)?;
        let scene = prepare_light(cut, admitted, room_video, clock)?.encode(room_video);
        Ok(Self {
            scene,
            standing: None,
            ordinary,
            language,
        })
    }

    #[must_use]
    pub const fn is_publication_pending(&self) -> bool {
        matches!(self.scene.pass, WorkPass::Prepared(_))
    }

    #[must_use]
    pub const fn phase(&self) -> BlackoutPhase {
        self.scene.phase
    }

    #[must_use]
    pub const fn is_awaiting_blank(&self) -> bool {
        matches!(self.scene.phase, BlackoutPhase::AwaitBlank)
    }

    #[must_use]
    pub fn has_final_work(&self) -> bool {
        self.scene.phase == BlackoutPhase::Fade
            && self.scene.light == ScreenLight::Lit(Level::BLACK.brighter())
    }

    pub fn worked(
        &mut self,
        LiveWork {
            room,
            machine:
                RoomMachine {
                    room_video,
                    clock,
                    progress,
                },
        }: LiveWork<'_>,
        standing: super::StandingFrame,
        cut: RoomCut,
    ) -> Result<Option<Blank>, Fault> {
        let mut scene = self.scene.clone();
        let RoomOpportunity::Pass(grant) =
            scenes::blackout::offer(&mut scene, cut.counts(), self.owners(room, progress))
        else {
            return Err(Fault::State);
        };
        let RoomWork::Locked(_) = grant.pass().work else {
            return Err(Fault::State);
        };
        let result = RoomPassResult {
            reach: Reach::NotReached,
            picture: PreparedPicture {
                timer_sprites: sprites(&room_video.clock_picture.prepared),
            },
        };
        let _ = grant.complete(&mut scene, result);
        self.scene = prepare_light(cut, scene, room_video, clock)?.encode(room_video);
        self.standing = Some(standing);
        if self.is_awaiting_blank() {
            Ok(Some(Blank::Ready))
        } else {
            Ok(None)
        }
    }

    pub fn into_blackout(
        self,
        departure: RoomDeparture<'_>,
        cartridge: &front_end::Cartridge,
        hud: LockedHud,
    ) -> Result<Transferred, TransferFault> {
        if self.is_awaiting_blank() && self.standing.is_some() {
            let RoomDeparture {
                room,
                room_video,
                progress,
            } = departure;
            let location = shaft_location(room);
            let capture = cartridge
                .capture_shaft_save(room, progress, location)
                .map_err(TransferFault::Cartridge)?;
            let state = State {
                owners: Owners {
                    scene: self.scene,
                    countdown: Countdown::Dormant,
                    run: capture.run,
                    live_map: capture.live_map,
                    location: capture.location,
                    health: room.health,
                },
                colours: departing_colours(room, room_video)?,
                cursor: room_video.video.batch.sprites,
                sprites: departing_sprites(room_video)?,
                platform: room_video.pending_platform(),
                hud: Some(hud),
            };
            Ok(Transferred {
                state,
                video: std::mem::take(&mut room_video.video),
            })
        } else {
            Err(TransferFault::Phase)
        }
    }
}

const fn shaft_location(room: &played::State) -> SaveLocation {
    SaveLocation {
        area: room.passage.room.area,
        station: room.passage.station,
    }
}

fn departing_sprites(video: &mut RoomVideo) -> Result<super::Tables, TransferFault> {
    video
        .sprite_tables
        .take()
        .ok_or(TransferFault::MissingSprites)
}

fn departing_colours(
    room: &played::State,
    video: &RoomVideo,
) -> Result<crate::exact::encode::staged::Staged<render::Palette, render::Palette>, TransferFault> {
    Ok(crate::exact::encode::staged::Staged {
        prepared: room.palette.current.clone(),
        published: video
            .published_palette
            .clone()
            .ok_or(TransferFault::MissingPalette)?,
    })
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
    MissingPalette,
    MissingSprites,
    Phase,
    Cartridge(front_end::Fault),
}

fn sprites(entries: &[played::clock_picture::ClockPiece]) -> Vec<TimerSprite> {
    entries
        .iter()
        .map(|piece| TimerSprite(crate::exact::sprites::attributes(piece.look).word()))
        .collect()
}

struct RoomPublication {
    cut: RoomCut,
    scene: BlackoutState,
}

fn admit(
    room: &played::State,
    room_video: &RoomVideo,
    handoff: &HandOn<ElevatorLock>,
    published_light: Option<ScreenLight>,
) -> Result<BlackoutState, Fault> {
    let Countdown::Begun(timer) = room.hud.countdown else {
        return Err(Fault::Timer);
    };
    ElevatorEntry {
        reach: ElevatorReach {
            hold: handoff.entry.hold,
            countdown: TimerCentiseconds(timer.time_left.hundredths()),
        },
        picture: PreparedPicture {
            timer_sprites: sprites(&room_video.clock_picture.prepared),
        },
        light: room.arrival.arrival.brightness,
        published: BlackoutPicture {
            light: published_light.ok_or(Fault::Picture)?,
            timer_sprites: sprites(&room_video.clock_picture.published),
        },
    }
    .admit()
    .map_err(|refused| match refused.fault {
        AdmissionFault::Light => Fault::Picture,
        AdmissionFault::Hold => Fault::State,
    })
}

fn prepare_light(
    cut: RoomCut,
    mut scene: BlackoutState,
    room_video: &RoomVideo,
    clock: played::frame::State,
) -> Result<RoomPublication, Fault> {
    let mut counts = cut.counts();
    if cut.publication.should_publish() {
        let _ = scenes::blackout::advance(&mut scene, &mut counts, BlackoutCut::Published);
        check_published(&scene, room_video)?;
    }
    if counts == super::counts(clock) {
        Ok(RoomPublication { cut, scene })
    } else {
        Err(Fault::State)
    }
}

fn check_published(scene: &BlackoutState, room_video: &RoomVideo) -> Result<(), Fault> {
    let WorkPass::Finished = scene.pass else {
        return Err(Fault::Picture);
    };
    if scene.published.timer_sprites == sprites(&room_video.clock_picture.published) {
        Ok(())
    } else {
        Err(Fault::Picture)
    }
}

impl RoomPublication {
    fn encode(self, room_video: &mut RoomVideo) -> BlackoutState {
        crate::exact::encode::light::carry_room_publication(
            room_video,
            self.scene.published.light,
            self.cut.publication,
        );
        crate::exact::encode::light::encode_live_blackout(
            &mut room_video.video,
            crate::exact::encode::light::StagedLight {
                prepared: self.scene.light,
                published: self.scene.published.light,
            },
            self.cut.display,
        );
        self.scene
    }
}

impl played::State {
    pub(in crate::production) fn hold_blackout(&mut self, live: LiveRoom) {
        self.blackout = Some(live);
    }

    pub fn publish_blackout(
        &mut self,
        RoomScreen { room_video, clock }: RoomScreen<'_>,
        cut: RoomCut,
    ) -> Result<(), Fault> {
        let live = self.blackout.as_mut().ok_or(Fault::State)?;
        let publication = prepare_light(cut, live.scene.clone(), room_video, clock)?;
        live.show_scene(publication.encode(room_video));
        Ok(())
    }

    pub fn advance_blackout(
        &mut self,
        machine: RoomMachine<'_>,
        standing: super::StandingFrame,
        cut: RoomCut,
    ) -> Result<Option<Blank>, Fault> {
        let mut scene = self.blackout.take().ok_or(Fault::State)?;
        let result = scene.worked(
            LiveWork {
                room: self,
                machine,
            },
            standing,
            cut,
        );
        self.blackout = Some(scene);
        result
    }
}
