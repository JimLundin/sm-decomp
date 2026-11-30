mod cartridge;
pub use cartridge::{Cartridge, CartridgeFrame, Platform};
mod file_select;
mod intro;
mod intro_actor;
mod intro_cannon;
mod intro_discovery;

pub use intro::{IntroTiming, PlayingIntro};
pub use intro_actor::{ActorFile, Actors, Battle};
pub use intro_discovery::DiscoveryRoom;
mod options;
mod power_on;
mod title;

use super::frame::Counts;
use crate::state::video::DmaChannel;
use screens_boot::{DriverUpload, PowerOnState};
use screens_file_select::{FrameOfWork, SaveMemory};
use screens_intro::{IntroContent, MusicRequest, TrackReply};
use types::file_select::{FileSelectState, WayOut as FileSelectWayOut};
use types::options::{FileBegins, OptionsState, Settings, WayOut};
use types::title::TitleState;
use types::{ControllerButton, RandomSequence, Set};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    PowerOn(Boot),
    Screens(Screens),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boot {
    pub model: PowerOnState,
    oam_dma: DmaChannel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screens {
    pub screen: Screen,
    pub counts: Counts,
    oam_dma: DmaChannel,
    pub enemy_staging: super::room_video::EnemyStaging,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    Title(TitleState),
    FileSelect(FileSelect),
    Options(Options),
    Intro(Box<PlayingIntro>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileSelect {
    pub menu: FileSelectState,
    pub frame: FrameOfWork,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub menu: OptionsState,
    pub actor: ActorFile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameInput {
    pub work: types::FrameEnd,
    pub upload: DriverUpload,
}

const fn finished(work: types::FrameEnd) -> u16 {
    match work {
        types::FrameEnd::NoneFinished => 0,
        types::FrameEnd::OneFinished(_) => 1,
        types::FrameEnd::TwoFinished(_) => 2,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub power_on: screens_boot::Rules,
    pub title: screens_title::Rules,
    pub file_select: screens_file_select::Rules,
    pub intro: screens_intro::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        power_on: screens_boot::Rules::REFERENCE,
        title: screens_title::Rules::REFERENCE,
        file_select: screens_file_select::Rules::REFERENCE,
        intro: screens_intro::Rules::REFERENCE,
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub intro: IntroContent,
    pub actors: Option<ActorsContent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorsContent {
    pub room: super::intro_rooms::ScopedContent,
    pub rules: super::intro_rooms::ScopedRules,
    pub encounter: data::assets::flashback::Scene,
    pub discovery: Option<super::discovery::Discovery>,
    pub missiles: super::intro_missiles::Content,
    pub pad: data::assets::playback::ScenePad,
}

pub trait Answers: SaveMemory {
    fn intro_timing(&self) -> IntroTiming;
    fn pending_buttons(&self) -> Set<ControllerButton>;
    fn sounds_waiting(&self) -> samus_appearance::SoundsWaiting;
    fn hurt(&self) -> Option<samus_appearance::PulseObservations>;
    fn settled_random(&self) -> RandomSequence;
    fn track(&self) -> TrackReply;
    fn file(&self) -> Option<FileStart>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStart {
    pub settings: Settings,
    pub begins: FileBegins,
    pub actor: ActorFile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Title(screens_title::TuneRequest),
    FileSelect(screens_file_select::MenuSound),
    Options(screens_options::MenuSound),
    IntroMusic(MusicRequest),
    IntroClick,
    Appearance(samus_appearance::SoundOffer),
    Discovery(screens_discovery::scene::SoundOffer),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Cartridge(crate::production::save_files::Fault),
    CartridgeReceipt,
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
        rules: &Rules,
        content: &Content,
        answers: &impl Answers,
    ) -> Result<Vec<Sound>, Fault> {
        let (next, sounds) = match self {
            Self::PowerOn(power_on) => power_on::step(*power_on, end, rules, content, answers)?,
            Self::Screens(screens) => {
                let (screens, sounds) = screens.clone().step(end.work, rules, content, answers)?;
                (Self::Screens(screens), sounds)
            }
        };
        *self = next;
        Ok(sounds)
    }
}

struct Stepped {
    screen: Screen,
    finished: u16,
    drawn: u16,
    sounds: Vec<Sound>,
}

impl Screens {
    fn settled(boot: Boot, answers: &impl Answers) -> Self {
        Self {
            screen: Screen::Title(TitleState::begun(boot.model.screen)),
            counts: Counts {
                finished_frames: boot.model.frames.0,
                random: answers.settled_random(),
            },
            oam_dma: boot.oam_dma,
            enemy_staging: super::room_video::EnemyStaging::Cleared,
        }
    }

    fn step(
        self,
        work: types::FrameEnd,
        rules: &Rules,
        content: &Content,
        answers: &impl Answers,
    ) -> Result<(Self, Vec<Sound>), Fault> {
        let stepped = match self.screen {
            Screen::Title(state) => {
                match file_select::begin_after_title(state, work, rules.file_select, answers) {
                    Some(begun) => begun,
                    None => title::step(state, work, rules.title)?,
                }
            }
            Screen::FileSelect(state) => match options::begin(&state, work, answers)? {
                Some(begun) => begun,
                None => file_select::step(state, work, rules.file_select, answers)?,
            },
            Screen::Options(state) => options::step(state, work, answers)?,
            Screen::Intro(state) => intro::step(
                *state,
                work,
                self.counts.finished_frames,
                rules.intro,
                content,
                answers,
            )?,
        };
        let screens = Self {
            screen: stepped.screen,
            counts: self.counts.after(stepped.finished, stepped.drawn),
            oam_dma: self.oam_dma,
            enemy_staging: self.enemy_staging,
        };
        Ok((screens, stepped.sounds))
    }
}

#[cfg(test)]
mod tests;
