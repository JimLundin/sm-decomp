mod cartridge;
#[path = "../../frame/front_end_continuation.rs"]
mod continuation;
#[path = "../../frame/front_end.rs"]
mod schedule;
pub use cartridge::{Cartridge, CartridgeFrame, Platform};
pub use continuation::{CheckpointContent, Continuation, Cut};
mod file_select;
pub(in crate::production) mod intro;
pub(in crate::production) mod intro_actor;
mod intro_cannon;
pub(in crate::production) mod intro_discovery;

pub use intro::PlayingIntro;
pub use intro_actor::{Actors, Battle};
pub use intro_discovery::DiscoveryRoom;
mod options;

use super::frame::State as FrameClock;
pub use flow::modes::Mode;
use flow::modes::{OpeningCutRefusal, OpeningMusicState};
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
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Screens {
    pub screen: Screen,
    pub opening: OpeningMusicState,
    pub enemy_staging: super::room_video::EnemyStaging,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Screen {
    Title(TitleState),
    FileSelect(FileSelect),
    Options(Options),
    Intro(Box<PlayingIntro>),
    SavedArrival(Box<scenes::arrival::SavedArrival>),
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
    pub load: flow::modes::MusicLoadTiming,
    pub work_end: flow::modes::OpeningWorkTiming,
}

pub(in crate::production) const fn finished(work: scenes::menu::FrameEnd) -> u16 {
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
    pub music: std::sync::Arc<sound::MusicBank>,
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
    fn intro_timing(&self) -> flow::modes::IntroCutTiming<'_>;
    fn pending_buttons(&self) -> Set<ControllerButton>;
    fn sounds_waiting(&self) -> player::appearance::SoundsWaiting;
    fn hurt(&self) -> Option<player::appearance::PulseObservations>;
    fn settled_random(&self) -> RandomSequence;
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
    pub intro_picture: Option<IntroPicturePublication>,
    pub sounds: Vec<Sound>,
    pub discovery: Option<super::discovery::Publication>,
    pub cartridge_boot: Option<::save_files::BootReport>,
    pub cartridge_work: Option<(::save_files::FrameOfWork, ::save_files::SaveWork)>,
    pub ceres_flight: Option<flow::modes::HandOn<()>>,
    pub music: flow::modes::OpeningCutReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntroPicturePublication;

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
    IntroCoverage(flow::modes::UnsupportedCutCoverage),
    Opening(OpeningCutRefusal),
    Intro(super::intro::Fault),
}

impl State {
    pub const AT_POWER_ON: Self = Self::PowerOn(Boot {
        model: PowerOnState::AT_POWER_ON,
    });

    pub fn step(
        &mut self,
        (clock, end): (&mut Option<FrameClock>, FrameInput),
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<Vec<Sound>, Fault> {
        let mut next = self.clone();
        let report = next.step_report((clock, end), context, answers)?;
        *self = next;
        Ok(report.sounds)
    }
}

pub struct Session<'a> {
    pub rules: &'a Rules,
    pub content: &'a Content,
}

#[derive(Default)]
pub(in crate::production) struct ScreenOutput {
    pub(in crate::production) clock: Option<FrameClock>,
    pub(in crate::production) intro_picture: Option<IntroPicturePublication>,
    pub(in crate::production) discovery: Option<super::discovery::Publication>,
    pub(in crate::production) draws: u16,
    pub(in crate::production) sounds: Vec<Sound>,
}

impl Screens {
    const fn settled(boot: Boot) -> Self {
        Self {
            screen: Screen::Title(TitleState::begun(boot.model.screen)),
            opening: OpeningMusicState::POWER_ON,
            enemy_staging: super::room_video::EnemyStaging::Cleared,
        }
    }
}

#[cfg(test)]
mod tests;
