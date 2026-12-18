mod cartridge;
#[path = "../../frame/front_end_continuation.rs"]
mod continuation;
#[path = "../../frame/front_end.rs"]
mod schedule;
pub use cartridge::{Cartridge, CartridgeFrame, Platform};
pub use continuation::{CheckpointContent, Continuation, Cut};
mod file_select;
mod intro;
mod intro_actor;
mod intro_cannon;
mod intro_discovery;

pub use intro::{IntroTiming, PlayingIntro};
pub use intro_actor::{Actors, Battle};
pub use intro_discovery::DiscoveryRoom;
mod options;
mod power_on;
mod title;

use super::frame::Counts;
use crate::state::video::DmaChannel;
pub use flow::modes::Mode;
use flow::modes::ModeEnd;
use scenes::boot::{DriverUpload, PowerOnState};
use scenes::file_select::FileSelectState;
use scenes::file_select::WayOut as FileSelectWayOut;
use scenes::file_select::{FrameOfWork, SaveMemory};
use scenes::intro::IntroContent;
use scenes::options::OptionsState;
use scenes::options::WayOut;
use scenes::title::TitleState;
use shared_random::RandomSequence;
use types::options::FileBegins;
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum State {
    PowerOn(Boot),
    Screens(Screens),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Boot {
    pub model: PowerOnState,
    oam_dma: DmaChannel,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Screens {
    pub screen: Screen,
    next_owner: Option<Mode>,
    pub counts: Counts,
    oam_dma: DmaChannel,
    pub enemy_staging: super::room_video::EnemyStaging,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Screen {
    Title(TitleState),
    FileSelect(FileSelect),
    Options(Options),
    Intro(Box<PlayingIntro>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileSelect {
    pub menu: FileSelectState,
    pub frame: FrameOfWork,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Options {
    pub menu: OptionsState,
    pub selected: FileStart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameInput {
    pub work: scenes::menu::FrameEnd,
    pub upload: DriverUpload,
}

const fn finished(work: scenes::menu::FrameEnd) -> u16 {
    match work {
        scenes::menu::FrameEnd::NoneFinished => 0,
        scenes::menu::FrameEnd::OneFinished(_) => 1,
        scenes::menu::FrameEnd::TwoFinished(_) => 2,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Rules {
    pub power_on: scenes::boot::Rules,
    pub title: scenes::title::Rules,
    pub file_select: scenes::file_select::Rules,
    pub intro: scenes::intro::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        power_on: scenes::boot::Rules::REFERENCE,
        title: scenes::title::Rules::REFERENCE,
        file_select: scenes::file_select::Rules::REFERENCE,
        intro: scenes::intro::Rules::REFERENCE,
    };
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Content {
    pub intro: IntroContent,
    pub actors: Option<ActorsContent>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ActorsContent {
    pub room: super::intro_rooms::ScopedContent,
    pub rules: super::intro_rooms::ScopedRules,
    pub encounter: data::assets::flashback::Scene,
    pub discovery: Option<super::discovery::Discovery>,
    pub missiles: super::intro_missiles::Content,
    pub pad: crate::production::playback::Content,
}

#[derive(Clone, Copy)]
pub struct AppearanceObservations {
    pub waiting: player::appearance::SoundsWaiting,
    pub hurt: Option<player::appearance::PulseObservations>,
}

pub trait Answers: SaveMemory {
    fn intro_timing(&self) -> IntroTiming;
    fn pending_buttons(&self) -> Set<ControllerButton>;
    fn sounds_waiting(&self) -> player::appearance::SoundsWaiting;
    fn hurt(&self) -> Option<player::appearance::PulseObservations>;
    fn settled_random(&self) -> RandomSequence;
    fn music(&self) -> Option<sound::MusicReply>;
    fn file(&self) -> Option<FileStart>;
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileStart {
    pub begins: FileBegins,
    pub entry: scenes::options::HandOn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Music(sound::MusicRequest),
    Menu(scenes::menu::MenuSound),
    IntroClick,
    Appearance(player::appearance::SoundOffer),
    Discovery(scenes::discovery::scene::SoundOffer),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    pub sounds: Vec<Sound>,
    pub discovery: Option<super::discovery::Publication>,
    pub ceres_flight: Option<super::flight::Journey>,
    pub mode: Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    CheckpointContent,
    Cartridge(crate::production::save_files::Fault),
    CartridgeReceipt,
    ModeEnd,
    TwoFinished,
    TitleLeft,
    FileSelectLeft(FileSelectWayOut),
    FileUnstarted,
    HandedOn(WayOut),
    IntroLanguage,
    Intro(super::intro::Fault),
}

impl State {
    pub const AT_POWER_ON: Self = Self::PowerOn(Boot {
        model: PowerOnState::AT_POWER_ON,
        oam_dma: DmaChannel::AT_POWER_ON,
    });

    #[must_use]
    pub const fn oam_dma(&self) -> DmaChannel {
        match self {
            Self::PowerOn(boot) => boot.oam_dma,
            Self::Screens(screens) => screens.oam_dma,
        }
    }

    pub fn step(
        &mut self,
        end: FrameInput,
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<Vec<Sound>, Fault> {
        self.step_report(end, context, answers)
            .map(|report| report.sounds)
    }

    fn step_report(
        &mut self,
        end: FrameInput,
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<FrameReport, Fault> {
        let (next, report) = match self {
            Self::PowerOn(power_on) => power_on::step(*power_on, end, context, answers)?,
            Self::Screens(screens) => {
                let (screens, report) = screens.clone().step(end.work, context, answers)?;
                (Self::Screens(screens), report)
            }
        };
        *self = next;
        Ok(report)
    }
}

pub struct Session<'a> {
    pub rules: &'a Rules,
    pub content: &'a Content,
}

struct Stepped {
    screen: Screen,
    discovery: Option<super::discovery::Publication>,
    finished: u16,
    drawn: u16,
    sounds: Vec<Sound>,
    end: Option<ModeEnd>,
}

impl Screens {
    fn settled(boot: Boot, answers: &impl Answers) -> Self {
        Self {
            screen: Screen::Title(TitleState::begun(boot.model.screen)),
            next_owner: None,
            counts: Counts {
                finished_frames: boot.model.frames.0,
                random: answers.settled_random(),
            },
            oam_dma: boot.oam_dma,
            enemy_staging: super::room_video::EnemyStaging::Cleared,
        }
    }
}

#[cfg(test)]
mod tests;
