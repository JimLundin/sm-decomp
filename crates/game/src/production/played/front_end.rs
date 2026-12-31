mod cartridge;
mod continuation;
mod schedule;
pub use cartridge::{Cartridge, CartridgeFrame, CartridgeWork, ClockedReport};
pub use continuation::{CheckpointContent, CheckpointScope, Continuation, Cut, Machine};
mod file_select;
pub(in crate::production) mod intro;
pub(in crate::production) mod intro_actor;
mod intro_cannon;
pub(in crate::production) mod intro_discovery;

pub use intro::PlayingIntro;
pub use intro_actor::{Actors, Battle};
pub use intro_discovery::DiscoveryRoom;
mod options;

use super::frame;
pub use flow::modes::Mode;
use flow::modes::{OpeningCutRefusal, OpeningMusicState};
use scenes::boot::{DriverUpload, PowerOnState};
use scenes::file_select::FileSelectState;
use scenes::file_select::{FrameOfWork, SaveMemory};
use scenes::intro::IntroContent;
use scenes::options::OptionsState;
use scenes::title::TitleState;
use types::options::FileBegins;
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum State<Opening> {
    PowerOn(PowerOnState),
    Screens(Screens<Opening>),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Screens<Opening> {
    pub screen: Screen,
    pub opening: Opening,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameStep {
    pub clock: Option<frame::State>,
    pub end: FrameInput,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpeningRules {
    pub screens: Rules,
    pub flashback: scenes::flashback::Rules,
}

impl OpeningRules {
    pub const REFERENCE: Self = Self {
        screens: Rules::REFERENCE,
        flashback: scenes::flashback::Rules::REFERENCE,
    };
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Content {
    pub music: sound::MusicBank,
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

pub struct Answers {
    pub save: SaveMemory,
    pub pending_buttons: Set<ControllerButton>,
    pub file: Option<FileStart>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileStart {
    pub begins: FileBegins,
    pub entry: scenes::options::HandOn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Music(sound::MusicRequest),
    Effect(sound::EffectOffer),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    pub intro_picture: Option<IntroPicture>,
    pub sounds: Vec<Sound>,
    pub discovery: Option<super::discovery::Publication>,
    pub cartridge_boot: Option<::save_files::BootReport>,
    pub cartridge_work: Option<CartridgeWork>,
    pub ceres_flight: Option<flow::modes::HandOn<()>>,
    pub music: flow::modes::OpeningCutReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroPicture {
    Published,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    CheckpointContent,
    Cartridge(crate::production::save_files::Fault),
    CartridgeReceipt,
    ModeEnd,
    TwoFinished,
    TitleLeft,
    FileSelectLeft(scenes::file_select::WayOut),
    FileUnstarted,
    HandedOn(scenes::options::WayOut),
    IntroLanguage,
    IntroCoverage(flow::modes::UnsupportedCutCoverage),
    Opening(OpeningCutRefusal),
    Intro(super::intro::Fault),
}

impl State<OpeningMusicState> {
    pub const AT_POWER_ON: Self = Self::PowerOn(PowerOnState::AT_POWER_ON);

    pub fn step(
        &mut self,
        frame: &mut FrameStep,
        context: &Session<'_>,
        answers: &Answers,
    ) -> Result<Vec<Sound>, Fault> {
        let mut next = self.clone();
        let report = next.step_report(frame, context, answers)?;
        *self = next;
        Ok(report.sounds)
    }
}

#[derive(Clone, Copy)]
pub struct Session<'a> {
    pub rules: &'a OpeningRules,
    pub content: &'a Content,
    pub intro_timing: flow::modes::IntroCutTiming,
}

pub(in crate::production) struct Producing<'a> {
    pub(in crate::production) context: Session<'a>,
    pub(in crate::production) answers: &'a Answers,
    pub(in crate::production) end: FrameInput,
    pub(in crate::production) output: &'a mut ScreenOutput,
}

#[derive(Default)]
pub(in crate::production) struct ScreenOutput {
    pub(in crate::production) clock: Option<frame::State>,
    pub(in crate::production) intro_picture: Option<IntroPicture>,
    pub(in crate::production) discovery: Option<super::discovery::Publication>,
    pub(in crate::production) draws: u16,
    pub(in crate::production) sounds: Vec<Sound>,
}

impl ScreenOutput {
    const fn record_draws(&mut self, draws: u16) {
        self.draws = types::bounded::add_words(self.draws, draws).value.get();
    }
}

impl Screens<OpeningMusicState> {
    const fn settled(screen: render::light::ScreenLight) -> Self {
        Self {
            screen: Screen::Title(TitleState::begun(screen)),
            opening: OpeningMusicState::POWER_ON,
            enemy_staging: super::room_video::EnemyStaging::Cleared,
        }
    }
}

#[cfg(test)]
mod tests;
