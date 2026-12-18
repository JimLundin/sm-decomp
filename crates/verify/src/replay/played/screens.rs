use super::platform::{Controller, music_reply};
use super::word;
use crate::replay::compare::Observation;
use crate::replay::{data_failure, result::Outcome};
use crate::source;
use game::production::played::front_end::{Mode, Platform, Screen, Screens, Sound};
use oracle_record::FrameRecord;
use scenes::file_select::{FileSelectStage, MenuState};
use scenes::file_select::{MenuItem, MenuPhase, WayOut as FileSelectWayOut};
use scenes::options::{DissolveCursor, OptionsItem, OptionsStage, SpecialItem, WayOut};
use scenes::title::TitleStage;
use shared_random::RandomSequence;
use types::file_select::Slot;
use types::options::{Language, Settings};
use types::{ControllerButton, Set};

const GAME_STATE: source::WramWord = source::WramWord {
    name: "GAME_STATE",
    offset: 0x0998,
};
const DEMO_COUNTDOWN: source::WramWord = source::WramWord {
    name: "TITLE_DEMO_TIMER",
    offset: 0x1F53,
};
const FILE_SELECT_CURSOR: source::WramWord = source::WramWord {
    name: "FILE_SELECT_CURSOR",
    offset: 0x0952,
};
const OPTIONS_CURSOR: source::WramWord = source::WramWord {
    name: "OPTIONS_CURSOR",
    offset: 0x099E,
};
const JAPANESE_TEXT: source::WramWord = source::WramWord {
    name: "JAPANESE_TEXT",
    offset: 0x09E2,
};
const MOONWALK: source::WramWord = source::WramWord {
    name: "MOONWALK",
    offset: 0x09E4,
};
const WEAPON_RESET: source::WramWord = source::WramWord {
    name: "ICON_CANCEL",
    offset: 0x09EA,
};
const MOSAIC: usize = 0x0057;
const MOSAIC_ON: u8 = 0x03;

const TITLE: u16 = 0x01;
const OPTIONS: u16 = 0x02;
const FILE_SELECT: u16 = 0x04;
const INTRO: u16 = 0x1E;

const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0F;

const MUSIC_QUEUE: usize = 0x0619;
const MUSIC_ENTRIES: usize = 8;
const LIBRARY_ONE: Library = Library {
    tag: 1,
    end: 0x0646,
    entries: 0x0656,
};
const LIBRARY_TWO: Library = Library {
    tag: 2,
    end: 0x0647,
    entries: 0x0666,
};
const LIBRARY_THREE: Library = Library {
    tag: 3,
    end: 0x0648,
    entries: 0x0676,
};
const RING: usize = 16;
const MUSIC: u8 = 0;
const SILENCE: u16 = 0;

#[derive(Clone, Copy)]
struct Library {
    tag: u8,
    end: usize,
    entries: usize,
}

pub(crate) fn pressed(controller: Controller) -> Set<ControllerButton> {
    game::exact::pad::bits()
        .map(|(button, bit)| (button, controller.pressed & bit != 0))
        .collect()
}

pub(crate) enum Completion {
    Native,
    Extra,
}

pub(crate) fn finished_frames(
    previous: &FrameRecord,
    current: &FrameRecord,
    completion: Completion,
) -> Result<u16, Outcome> {
    let interrupts = word(&current.wram, source::NMI_FRAME_COUNTER_INCLUDING_LAG)?.wrapping_sub(
        word(&previous.wram, source::NMI_FRAME_COUNTER_INCLUDING_LAG)?,
    );
    match (super::finished(current), interrupts, completion) {
        (false, 0..=2, Completion::Native) => Ok(0),
        (true, 1 | 2, Completion::Native) => Ok(1),
        (true, 2, Completion::Extra) => Ok(2),
        _ => Err(data_failure(None, "played frames finished in the interval")),
    }
}

pub(crate) struct Borrowed {
    settled_random: RandomSequence,
    music: Option<sound::MusicReply>,
    appearance: game::production::played::front_end::AppearanceObservations,
    declarations: Option<Vec<scenes::intro::CutPermissions>>,
}

impl Borrowed {
    pub(crate) fn read(
        began: &FrameRecord,
        previous: &FrameRecord,
        declarations: Option<Vec<scenes::intro::CutPermissions>>,
    ) -> Result<Self, Outcome> {
        Ok(Self {
            declarations,
            appearance: game::production::played::front_end::AppearanceObservations {
                waiting: crate::replay::appearance::sounds_waiting(&began.wram)?,
                hurt: crate::replay::appearance::hurt(&began.wram).ok(),
            },
            settled_random: super::frame::random(&previous.wram)?,
            music: music_reply(&began.wram).ok(),
        })
    }
}

impl Platform for Borrowed {
    fn intro_timing(&self) -> flow::modes::IntroCutTiming<'_> {
        match &self.declarations {
            Some(cuts) => flow::modes::IntroCutTiming::Exceptional(cuts),
            None => flow::modes::IntroCutTiming::Ordinary,
        }
    }
    fn sounds_waiting(&self) -> player::appearance::SoundsWaiting {
        self.appearance.waiting
    }
    fn hurt(&self) -> Option<player::appearance::PulseObservations> {
        self.appearance.hurt
    }
    fn settled_random(&self) -> RandomSequence {
        self.settled_random
    }

    fn music(&self) -> Option<sound::MusicReply> {
        self.music.clone()
    }
}

#[derive(Clone)]
pub(crate) struct Queues {
    music: [u16; MUSIC_ENTRIES],
    ends: [u8; 3],
}

impl Queues {
    pub(crate) fn read(record: &FrameRecord) -> Result<Self, Outcome> {
        let bad = || data_failure(None, "played sound queues");
        let wram = &record.wram;
        let mut music = [0; MUSIC_ENTRIES];
        for (at, entry) in music.iter_mut().enumerate() {
            let offset = MUSIC_QUEUE.wrapping_add(at.wrapping_mul(2));
            *entry = wram
                .get(offset..offset.wrapping_add(2))
                .and_then(|bytes| bytes.try_into().ok())
                .map(u16::from_le_bytes)
                .ok_or_else(bad)?;
        }
        let end = |library: &Library| wram.get(library.end).copied().ok_or_else(bad);
        Ok(Self {
            music,
            ends: [end(&LIBRARY_ONE)?, end(&LIBRARY_TWO)?, end(&LIBRARY_THREE)?],
        })
    }

    pub(crate) fn effects_added(&self, record: &FrameRecord) -> Result<Vec<[u8; 3]>, Outcome> {
        Ok(self
            .added(record, SoundQueues::Common)?
            .into_iter()
            .filter(|sound| sound[0] != MUSIC)
            .collect())
    }

    pub(crate) fn added(
        &self,
        record: &FrameRecord,
        queues: SoundQueues,
    ) -> Result<Vec<[u8; 3]>, Outcome> {
        let now = Self::read(record)?;
        let music = now
            .music
            .iter()
            .zip(self.music)
            .filter(|&(&entry, before)| entry != 0 && entry != before)
            .map(|(&entry, _)| Ok(code(MUSIC, entry)));
        let effects = [LIBRARY_ONE, LIBRARY_TWO, LIBRARY_THREE]
            .into_iter()
            .zip(self.ends)
            .zip(now.ends)
            .filter(|((library, _), _)| {
                library.tag != LIBRARY_TWO.tag || queues == SoundQueues::Discovery
            })
            .flat_map(|((library, before), after)| queue_entries(record, library, before, after));
        let mut added = music.chain(effects).collect::<Result<Vec<_>, _>>()?;
        added.sort_unstable();
        Ok(added)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SoundQueues {
    Common,
    Discovery,
}

fn queue_entries(
    record: &FrameRecord,
    library: Library,
    before: u8,
    after: u8,
) -> impl Iterator<Item = Result<[u8; 3], Outcome>> {
    let count = usize::from(after.wrapping_sub(before)) % RING;
    (0..count).map(move |step| {
        let slot = usize::from(before).wrapping_add(step) % RING;
        let entry = record
            .wram
            .get(library.entries.wrapping_add(slot))
            .copied()
            .ok_or_else(|| data_failure(None, "played sound queues"))?;
        Ok(code(library.tag, u16::from(entry)))
    })
}

const fn code(queue: u8, number: u16) -> [u8; 3] {
    let [low, high] = number.to_le_bytes();
    [queue, low, high]
}

pub(crate) fn sound_code(sound: Sound) -> Option<[u8; 3]> {
    use scenes::menu::MenuSound;
    Some(match sound {
        Sound::Music(request) => {
            return crate::replay::music_request::entry(&request.change)
                .filter(|&entry| entry != SILENCE)
                .map(|entry| code(MUSIC, entry));
        }
        Sound::Menu(MenuSound::MenuOpens) => code(LIBRARY_THREE.tag, 0x01),
        Sound::Menu(MenuSound::CursorMoved) => code(LIBRARY_ONE.tag, 0x37),
        Sound::Menu(MenuSound::ChoiceMade) => code(LIBRARY_ONE.tag, 0x2A),
        Sound::Menu(MenuSound::Selected) => code(LIBRARY_ONE.tag, 0x38),
        Sound::Appearance(offer) => {
            use player::appearance::{Sound as Cue, SoundQueue};
            let queue = match offer.queue {
                SoundQueue::Footsteps => LIBRARY_THREE.tag,
                SoundQueue::Samus => LIBRARY_ONE.tag,
            };
            let number = match offer.sound {
                Cue::Footstep => 0x06,
                Cue::Boosting => 0x03,
                Cue::PlainSpin => 0x31,
                Cue::SpaceJump => 0x3e,
                Cue::ScrewAttack => 0x33,
                Cue::SpinEnded => 0x32,
                Cue::SamusSilence => 0x02,
                Cue::Hurt => 0x35,
            };
            code(queue, number)
        }
        Sound::Discovery(offer) => {
            let [library, number] = offer.sound.0.to_be_bytes();
            [library, number, 0]
        }
        Sound::IntroClick => code(LIBRARY_THREE.tag, 0x0D),
    })
}

#[derive(Default)]
pub(crate) struct Pairs {
    pub(crate) expected: Vec<Observation>,
    pub(crate) actual: Vec<Observation>,
}

impl Pairs {
    fn push(&mut self, field: &str, expected: i64, actual: i64) {
        self.expected.push(Observation::quantity(field, expected));
        self.actual.push(Observation::quantity(field, actual));
    }

    fn push_bytes(&mut self, field: &str, expected: Vec<u8>, actual: Vec<u8>) {
        self.expected.push(Observation {
            field: field.into(),
            bytes: expected,
        });
        self.actual.push(Observation {
            field: field.into(),
            bytes: actual,
        });
    }
}

pub(crate) struct Asked {
    pub(crate) expected: Vec<[u8; 3]>,
    pub(crate) played: Vec<[u8; 3]>,
}

pub(crate) fn expected_mode(wram: &[u8], previous: Mode) -> Result<Mode, Outcome> {
    let mode = match word(wram, GAME_STATE)? {
        TITLE => Mode::Title,
        FILE_SELECT => Mode::FileSelect,
        OPTIONS => Mode::Options,
        INTRO if super::flight::starts(wram)? => Mode::FlightToCeres,
        INTRO => Mode::Intro,
        _ if previous == Mode::PowerOn => Mode::PowerOn,
        _ => return Err(data_failure(None, "recorded front-end mode")),
    };
    Ok(mode)
}

pub(crate) fn compared(
    record: &FrameRecord,
    (screens, clock): (&Screens, game::production::played::frame::State),
    asked: Option<Asked>,
) -> Result<Pairs, Outcome> {
    let wram = &record.wram;
    let mut pairs = Pairs::default();
    pairs.push(
        "front-end.screen",
        i64::from(record.ppu.inidisp & (BLANK | LEVEL)),
        i64::from(screen(&screens.screen)),
    );
    if let Some(state) = game_state(&screens.screen) {
        pairs.push(
            "front-end.game-state",
            i64::from(word(wram, GAME_STATE)?),
            i64::from(state),
        );
    }
    pairs.push(
        "front-end.finished-frames",
        i64::from(word(wram, source::NMI_FRAME_COUNTER_WORD)?),
        i64::from(clock.finished_frames),
    );
    if let Screen::Title(title) = &screens.screen
        && let TitleStage::TitleScreen { countdown } | TitleStage::Leaving { countdown, .. } =
            title.stage
    {
        pairs.push(
            "title.countdown",
            i64::from(word(wram, DEMO_COUNTDOWN)?),
            i64::from(countdown.get()),
        );
    }
    if !super::finished(record) {
        return Ok(pairs);
    }
    pairs.push(
        "front-end.random",
        i64::from(word(wram, source::RANDOM_NUMBER)?),
        i64::from(clock.random.number.0),
    );
    if let Some(asked) = asked {
        pairs.push_bytes(
            "front-end.sounds",
            asked.expected.concat(),
            asked.played.concat(),
        );
    }
    match &screens.screen {
        Screen::Title(_) | Screen::Intro(_) => {}
        Screen::SavedArrival(pending) => settings(&mut pairs, wram, pending.start.settings)?,
        Screen::FileSelect(file_select) => {
            if let FileSelectStage::Menu(MenuState { cursor, .. }) = file_select.menu.stage {
                pairs.push(
                    "file-select.cursor",
                    i64::from(word(wram, FILE_SELECT_CURSOR)?),
                    file_select_cursor(cursor),
                );
            }
        }
        Screen::Options(options) => {
            let menu = options.menu;
            if let Some(cursor) = options_cursor(menu.stage) {
                pairs.push(
                    "options.cursor",
                    i64::from(word(wram, OPTIONS_CURSOR)?),
                    cursor,
                );
            }
            let mosaic = wram
                .get(MOSAIC)
                .copied()
                .ok_or_else(|| data_failure(None, "played mosaic"))?;
            let recorded = if mosaic & MOSAIC_ON == MOSAIC_ON {
                i64::from(mosaic >> 4)
            } else {
                -1
            };
            pairs.push("options.blocks", recorded, blocks(menu.stage));
            settings(&mut pairs, wram, menu.settings)?;
        }
    }
    Ok(pairs)
}

fn settings(pairs: &mut Pairs, wram: &[u8], settings: Settings) -> Result<(), Outcome> {
    let japanese = settings.language == Language::Japanese;
    for (field, at, on) in [
        ("options.japanese", JAPANESE_TEXT, japanese),
        (
            "options.weapon-reset",
            WEAPON_RESET,
            settings.weapon_reset.into(),
        ),
        ("options.moonwalk", MOONWALK, settings.moonwalk.into()),
    ] {
        let observed = word(wram, at)?;
        pairs.push(field, i64::from(observed), i64::from(on));
    }
    Ok(())
}

fn screen(screen: &Screen) -> u8 {
    let light = match screen {
        Screen::Title(title) => title.screen,
        Screen::FileSelect(file_select) => file_select.menu.screen,
        Screen::Options(options) => options.menu.screen,
        Screen::Intro(intro) => intro.scene.intro.brightness,
        Screen::SavedArrival(pending) => pending.light,
    };
    super::power_on::display(light)
}

const fn game_state(screen: &Screen) -> Option<u16> {
    match screen {
        Screen::Title(title) => match title.stage {
            TitleStage::FileSelectBegins => Some(FILE_SELECT),
            TitleStage::OpeningPlays | TitleStage::DemoBegins => None,
            TitleStage::Begun
            | TitleStage::Loading
            | TitleStage::SkipDimming
            | TitleStage::Preparing
            | TitleStage::Brightening
            | TitleStage::TitleScreen { .. }
            | TitleStage::Leaving { .. } => Some(TITLE),
        },
        Screen::FileSelect(file_select) => match file_select.menu.stage {
            FileSelectStage::Menu(MenuState {
                phase: MenuPhase::Out(FileSelectWayOut::OptionsBegin),
                ..
            }) => Some(OPTIONS),
            FileSelectStage::Menu(MenuState {
                phase: MenuPhase::Out(_),
                ..
            }) => None,
            FileSelectStage::Menu(_) | FileSelectStage::Loading(_) => Some(FILE_SELECT),
        },
        Screen::Intro(_) => Some(INTRO),
        Screen::SavedArrival(_) => None,
        Screen::Options(options) => match options.menu.stage {
            OptionsStage::HandedOn(
                WayOut::EscapeBegins
                | WayOut::CeresBegins
                | WayOut::PlayContinues
                | WayOut::FileSelectAgain
                | WayOut::ControlsBegin,
            ) => None,
            OptionsStage::HandedOn(WayOut::IntroBegins)
            | OptionsStage::Loading(_)
            | OptionsStage::Brightening(_)
            | OptionsStage::Choosing(_)
            | OptionsStage::Special(_)
            | OptionsStage::DissolvingOut(_)
            | OptionsStage::DissolvingIn(_)
            | OptionsStage::Leaving { .. }
            | OptionsStage::Returning(_) => Some(OPTIONS),
        },
    }
}

const fn file_select_cursor(cursor: MenuItem) -> i64 {
    match cursor {
        MenuItem::File(Slot::First) => 0,
        MenuItem::File(Slot::Second) => 1,
        MenuItem::File(Slot::Third) => 2,
        MenuItem::Copy => 3,
        MenuItem::Clear => 4,
        MenuItem::Exit => 5,
    }
}

const fn options_cursor(stage: OptionsStage) -> Option<i64> {
    match stage {
        OptionsStage::Brightening(item)
        | OptionsStage::Choosing(item)
        | OptionsStage::Returning(item)
        | OptionsStage::Leaving { cursor: item, .. } => Some(match item {
            OptionsItem::StartGame => 0,
            OptionsItem::EnglishText => 1,
            OptionsItem::JapaneseText => 2,
            OptionsItem::ControllerSettings => 3,
            OptionsItem::SpecialSettings => 4,
        }),
        OptionsStage::Special(item) => Some(match item {
            SpecialItem::WeaponReset => 0,
            SpecialItem::Moonwalk => 1,
            SpecialItem::End => 2,
        }),
        OptionsStage::DissolvingOut(dissolving) | OptionsStage::DissolvingIn(dissolving) => {
            Some(match dissolving.cursor {
                DissolveCursor::StartGame => 0,
                DissolveCursor::ControllerSettings => 3,
                DissolveCursor::SpecialSettings => 4,
            })
        }
        OptionsStage::Loading(_) | OptionsStage::HandedOn(_) => None,
    }
}

fn blocks(stage: OptionsStage) -> i64 {
    match stage {
        OptionsStage::DissolvingOut(dissolving) | OptionsStage::DissolvingIn(dissolving) => {
            i64::from(dissolving.blocks.get())
        }
        OptionsStage::Loading(_)
        | OptionsStage::Brightening(_)
        | OptionsStage::Choosing(_)
        | OptionsStage::Special(_)
        | OptionsStage::Leaving { .. }
        | OptionsStage::Returning(_)
        | OptionsStage::HandedOn(_) => -1,
    }
}
