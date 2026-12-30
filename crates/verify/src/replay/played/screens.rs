use super::platform::Controller;
use super::word;
use crate::replay::compare::Observation;
use crate::replay::light::ObservedLight;
use crate::replay::{data_failure, result::Outcome};
use crate::source;
use flow::modes::OpeningMusicState;
use game::production::played::front_end::{Mode, Screen, Screens, Sound};
use oracle_record::FrameRecord;
use scenes::file_select::{self, MenuItem, MenuPhase};
use scenes::file_select::{FileSelectStage, MenuState};
use scenes::options::{DissolveCursor, OptionsItem, OptionsStage, SpecialItem, WayOut};
use scenes::title::{TitleStage, TitleState};
use sound::SoundGroup;
use types::options::{Language, Settings, SpecialSetting};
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

const RING: usize = 16;

struct NativeQueue {
    end: usize,
    entries: usize,
}

impl NativeQueue {
    const fn at(group: SoundGroup) -> Self {
        match group {
            SoundGroup::Action => Self {
                end: 0x0646,
                entries: 0x0656,
            },
            SoundGroup::Ambient => Self {
                end: 0x0647,
                entries: 0x0666,
            },
            SoundGroup::Contact => Self {
                end: 0x0648,
                entries: 0x0676,
            },
        }
    }
}

pub(crate) fn pressed(controller: Controller) -> Set<ControllerButton> {
    controller.pad().pressed
}

pub(super) fn frame_end(
    record: &oracle_record::FrameRecord,
    controller: Controller,
) -> scenes::menu::FrameEnd {
    if super::is_finished(record) {
        scenes::menu::FrameEnd::OneFinished(pressed(controller))
    } else {
        scenes::menu::FrameEnd::NoneFinished
    }
}

pub(crate) enum Completion {
    Native,
    Extra,
}

enum FrameState {
    Finished,
    Open,
}

impl FrameState {
    const fn of(record: &FrameRecord) -> Self {
        if super::is_finished(record) {
            Self::Finished
        } else {
            Self::Open
        }
    }
}

pub(crate) fn finished_frames(
    previous: &FrameRecord,
    current: &FrameRecord,
    completion: Completion,
) -> Result<u16, Outcome> {
    let interrupts = word(&current.wram, source::NMI_FRAME_TOTAL)?
        .wrapping_sub(word(&previous.wram, source::NMI_FRAME_TOTAL)?);
    match (FrameState::of(current), interrupts, completion) {
        (FrameState::Open, 0..=2, Completion::Native) => Ok(0),
        (FrameState::Finished, 1 | 2, Completion::Native) => Ok(1),
        (FrameState::Finished, 2, Completion::Extra) => Ok(2),
        _ => Err(data_failure(None, "played frames finished in the interval")),
    }
}

#[derive(Clone)]
pub(super) struct Queues {
    action: u8,
    ambient: u8,
    contact: u8,
}

impl Queues {
    pub(crate) fn read(record: &FrameRecord) -> Result<Self, Outcome> {
        let wram = &record.wram;
        let end = |group| {
            wram.get(NativeQueue::at(group).end)
                .copied()
                .ok_or_else(queue_failure)
        };
        Ok(Self {
            action: end(SoundGroup::Action)?,
            ambient: end(SoundGroup::Ambient)?,
            contact: end(SoundGroup::Contact)?,
        })
    }

    pub(super) fn added(
        &self,
        record: &FrameRecord,
        queues: SoundQueues,
    ) -> Result<Vec<QueuedSound>, Outcome> {
        let now = Self::read(record)?;
        let effects = [SoundGroup::Action, SoundGroup::Ambient, SoundGroup::Contact]
            .into_iter()
            .filter(|&group| group != SoundGroup::Ambient || queues == SoundQueues::All)
            .flat_map(|group| queue_entries(record, group, self.end(group), now.end(group)));
        let mut added = effects.collect::<Result<Vec<QueuedSound>, Outcome>>()?;
        added.sort_unstable_by(|left, right| left.queue_order(*right));
        Ok(added)
    }

    const fn end(&self, group: SoundGroup) -> u8 {
        match group {
            SoundGroup::Action => self.action,
            SoundGroup::Ambient => self.ambient,
            SoundGroup::Contact => self.contact,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SoundQueues {
    Common,
    All,
}

fn queue_entries(
    record: &FrameRecord,
    group: SoundGroup,
    before: u8,
    after: u8,
) -> impl Iterator<Item = Result<QueuedSound, Outcome>> {
    let NativeQueue { entries, .. } = NativeQueue::at(group);
    let count = usize::from(after.wrapping_sub(before)) % RING;
    (0..count)
        .map(move |step| usize::from(before).wrapping_add(step) % RING)
        .map(move |slot| queue_entry(record, group, entries.wrapping_add(slot)))
}

fn queue_entry(record: &FrameRecord, group: SoundGroup, at: usize) -> Result<QueuedSound, Outcome> {
    let entry = record.wram.get(at).copied().ok_or_else(queue_failure)?;
    Ok(QueuedSound {
        group,
        number: entry,
    })
}

fn queue_failure() -> Outcome {
    data_failure(None, "played sound queues")
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(super) struct QueuedSound {
    pub(super) group: SoundGroup,
    pub(super) number: u8,
}

impl QueuedSound {
    pub(super) fn queue_order(self, other: Self) -> std::cmp::Ordering {
        NativeQueue::at(self.group)
            .end
            .cmp(&NativeQueue::at(other.group).end)
            .then(self.number.cmp(&other.number))
    }
}

pub(super) fn opening_sounds(
    effects: &sound::EffectBank,
    report: &[Sound],
    sounds: &mut Vec<QueuedSound>,
) -> Result<(), Outcome> {
    for request in report {
        if let &Sound::Effect(offer) = request {
            let crate::replay::sender_offer::OpeningCue {
                group,
                byte: number,
                ..
            } = crate::replay::sender_offer::opening(effects, offer)?;
            sounds.push(QueuedSound { group, number });
        }
    }
    Ok(())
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

    fn push_named<T: serde::Serialize>(
        &mut self,
        field: &str,
        expected: &T,
        actual: &T,
    ) -> Result<(), Outcome> {
        let expected_field = Observation::encoded(field, expected)?;
        let actual_field = Observation::encoded(field, actual)?;
        self.expected.push(expected_field);
        self.actual.push(actual_field);
        Ok(())
    }
}

pub(super) struct Asked {
    pub(super) expected: Vec<QueuedSound>,
    pub(super) played: Vec<QueuedSound>,
}

const fn recorded_mode(raw: u16) -> Option<Mode> {
    match raw {
        TITLE => Some(Mode::Title),
        FILE_SELECT => Some(Mode::FileSelect),
        OPTIONS => Some(Mode::Options),
        INTRO => Some(Mode::Intro),
        _ => None,
    }
}

pub(crate) fn expected_mode(wram: &[u8], previous: Mode) -> Result<Mode, Outcome> {
    match (recorded_mode(word(wram, GAME_STATE)?), previous) {
        (Some(Mode::Intro), _) => intro_mode(wram),
        (Some(mode), _) => Ok(mode),
        (None, Mode::PowerOn) => Ok(Mode::PowerOn),
        (None, _) => Err(data_failure(None, "recorded front-end mode")),
    }
}

fn intro_mode(wram: &[u8]) -> Result<Mode, Outcome> {
    if super::flight::start(wram)? == super::flight::Start::Begins {
        Ok(Mode::FlightToCeres)
    } else {
        Ok(Mode::Intro)
    }
}

pub(super) fn compared(
    record: &FrameRecord,
    screens: &Screens<OpeningMusicState>,
    clock: game::production::played::frame::State,
    asked: Option<Asked>,
) -> Result<Pairs, Outcome> {
    let pairs = opening_pairs(record, screens, clock.finished_frames)?;
    let shared_random::RandomNumber(random) = clock.random.number;
    match FrameState::of(record) {
        FrameState::Open => Ok(pairs),
        FrameState::Finished => {
            finished_pairs(record, screens, FinishedClock { random, asked }, pairs)
        }
    }
}

fn opening_pairs(
    record: &FrameRecord,
    screens: &Screens<OpeningMusicState>,
    finished_frames: u16,
) -> Result<Pairs, Outcome> {
    let wram = &record.wram;
    let mut pairs = Pairs::default();
    pairs.push_named(
        "front-end.screen",
        &ObservedLight::recorded(record.ppu.inidisp),
        &screen(&screens.screen),
    )?;
    if let Some(state) = game_state(&screens.screen) {
        let raw = word(wram, GAME_STATE)?;
        pairs.push_named(
            "front-end.game-state",
            &RecordedChoice::read(raw, recorded_mode(raw)),
            &RecordedChoice::Recognized(state),
        )?;
    }
    pairs.push(
        "front-end.finished-frames",
        i64::from(word(wram, source::NMI_FRAME_COUNTER)?),
        i64::from(finished_frames),
    );
    if let Screen::Title(TitleState {
        stage: TitleStage::TitleScreen { countdown } | TitleStage::Leaving { countdown, .. },
        ..
    }) = &screens.screen
    {
        pairs.push(
            "title.countdown",
            i64::from(word(wram, DEMO_COUNTDOWN)?),
            i64::from(countdown.get()),
        );
    }
    Ok(pairs)
}

struct FinishedClock {
    random: u16,
    asked: Option<Asked>,
}

fn finished_pairs(
    record: &FrameRecord,
    screens: &Screens<OpeningMusicState>,
    FinishedClock { random, asked }: FinishedClock,
    mut pairs: Pairs,
) -> Result<Pairs, Outcome> {
    let wram = &record.wram;
    pairs.push(
        "front-end.random",
        i64::from(word(wram, source::RANDOM_NUMBER)?),
        i64::from(random),
    );
    if let Some(requested) = asked {
        pairs.push_named("front-end.sounds", &requested.expected, &requested.played)?;
    }
    match &screens.screen {
        Screen::Title(_) | Screen::Intro(_) => {}
        Screen::SavedArrival(pending) => settings(&mut pairs, wram, pending.start.settings)?,
        Screen::FileSelect(file_select) => {
            if let FileSelectStage::Menu(MenuState { cursor, .. }) = file_select.menu.stage {
                file_select_cursor(&mut pairs, wram, cursor)?;
            }
        }
        Screen::Options(options) => options_pairs(&mut pairs, wram, options.menu)?,
    }
    Ok(pairs)
}

fn file_select_cursor(pairs: &mut Pairs, wram: &[u8], cursor: MenuItem) -> Result<(), Outcome> {
    let raw = word(wram, FILE_SELECT_CURSOR)?;
    let recorded =
        RecordedChoice::read(raw, MenuItem::TOP_TO_BOTTOM.get(usize::from(raw)).copied());
    pairs.push_named(
        "file-select.cursor",
        &recorded,
        &RecordedChoice::Recognized(cursor),
    )
}

fn options_pairs(
    pairs: &mut Pairs,
    wram: &[u8],
    menu: scenes::options::OptionsState,
) -> Result<(), Outcome> {
    if let Some(cursor) = options_cursor(menu.stage) {
        let raw = word(wram, OPTIONS_CURSOR)?;
        pairs.push_named(
            "options.cursor",
            &cursor.recorded(raw),
            &RecordedChoice::Recognized(cursor),
        )?;
    }
    let mosaic = wram
        .get(MOSAIC)
        .copied()
        .ok_or_else(|| data_failure(None, "played mosaic"))?;
    let recorded = if mosaic & MOSAIC_ON == MOSAIC_ON {
        Some(mosaic >> 4)
    } else {
        None
    };
    pairs.push_named("options.blocks", &recorded, &blocks(menu.stage))?;
    settings(pairs, wram, menu.settings)
}

#[derive(serde::Serialize)]
enum RecordedChoice<T> {
    Recognized(T),
    Unrecognized(u16),
}

impl<T> RecordedChoice<T> {
    fn read(raw: u16, setting: Option<T>) -> Self {
        let Some(selected) = setting else {
            return Self::Unrecognized(raw);
        };
        Self::Recognized(selected)
    }
}

fn settings(pairs: &mut Pairs, wram: &[u8], settings: Settings) -> Result<(), Outcome> {
    let language = match word(wram, JAPANESE_TEXT)? {
        0 => RecordedChoice::Recognized(Language::English),
        1 => RecordedChoice::Recognized(Language::Japanese),
        raw => RecordedChoice::Unrecognized(raw),
    };
    pairs.push_named(
        "options.japanese",
        &language,
        &RecordedChoice::Recognized(settings.language),
    )?;
    special_setting(
        pairs,
        "options.weapon-reset",
        word(wram, WEAPON_RESET)?,
        settings.weapon_reset,
    )?;
    special_setting(
        pairs,
        "options.moonwalk",
        word(wram, MOONWALK)?,
        settings.moonwalk,
    )
}

fn special_setting(
    pairs: &mut Pairs,
    field: &str,
    recorded: u16,
    actual: SpecialSetting,
) -> Result<(), Outcome> {
    let observed = match recorded {
        0 => RecordedChoice::Recognized(SpecialSetting::Off),
        1 => RecordedChoice::Recognized(SpecialSetting::On),
        raw => RecordedChoice::Unrecognized(raw),
    };
    pairs.push_named(field, &observed, &RecordedChoice::Recognized(actual))
}

fn screen(screen: &Screen) -> ObservedLight {
    let light = match screen {
        Screen::Title(title) => title.screen,
        Screen::FileSelect(file_select) => file_select.menu.screen,
        Screen::Options(options) => options.menu.screen,
        Screen::Intro(intro) => intro.scene.intro.brightness,
        Screen::SavedArrival(pending) => pending.light,
    };
    super::power_on::display(light)
}

const fn game_state(screen: &Screen) -> Option<Mode> {
    match screen {
        Screen::Title(title) => match title.stage {
            TitleStage::FileSelectBegins => Some(Mode::FileSelect),
            TitleStage::OpeningPlays | TitleStage::DemoBegins => None,
            TitleStage::Begun
            | TitleStage::Loading
            | TitleStage::SkipDimming
            | TitleStage::Preparing
            | TitleStage::Brightening
            | TitleStage::TitleScreen { .. }
            | TitleStage::Leaving { .. } => Some(Mode::Title),
        },
        Screen::FileSelect(file_select) => match file_select.menu.stage {
            FileSelectStage::Menu(MenuState {
                phase: MenuPhase::Out(file_select::WayOut::OptionsBegin),
                ..
            }) => Some(Mode::Options),
            FileSelectStage::Menu(MenuState {
                phase: MenuPhase::Out(_),
                ..
            }) => None,
            FileSelectStage::Menu(_) | FileSelectStage::Loading(_) => Some(Mode::FileSelect),
        },
        Screen::Intro(_) => Some(Mode::Intro),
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
            | OptionsStage::Returning(_) => Some(Mode::Options),
        },
    }
}

#[derive(Clone, Copy, serde::Serialize)]
enum OptionsCursor {
    Main(OptionsItem),
    Special(SpecialItem),
}

impl OptionsCursor {
    fn recorded(self, raw: u16) -> RecordedChoice<Self> {
        use OptionsItem::{
            ControllerSettings, EnglishText, JapaneseText, SpecialSettings, StartGame,
        };
        use SpecialItem::{End, Moonwalk, WeaponReset};
        let item = match self {
            Self::Main(_) => [
                StartGame,
                EnglishText,
                JapaneseText,
                ControllerSettings,
                SpecialSettings,
            ]
            .get(usize::from(raw))
            .copied()
            .map(Self::Main),
            Self::Special(_) => [WeaponReset, Moonwalk, End]
                .get(usize::from(raw))
                .copied()
                .map(Self::Special),
        };
        RecordedChoice::read(raw, item)
    }
}

const fn options_cursor(stage: OptionsStage) -> Option<OptionsCursor> {
    match stage {
        OptionsStage::Brightening(item)
        | OptionsStage::Choosing(item)
        | OptionsStage::Returning(item)
        | OptionsStage::Leaving { cursor: item, .. } => Some(OptionsCursor::Main(item)),
        OptionsStage::Special(item) => Some(OptionsCursor::Special(item)),
        OptionsStage::DissolvingOut(dissolving) | OptionsStage::DissolvingIn(dissolving) => {
            Some(OptionsCursor::Main(match dissolving.cursor {
                DissolveCursor::StartGame => OptionsItem::StartGame,
                DissolveCursor::ControllerSettings => OptionsItem::ControllerSettings,
                DissolveCursor::SpecialSettings => OptionsItem::SpecialSettings,
            }))
        }
        OptionsStage::Loading(_) | OptionsStage::HandedOn(_) => None,
    }
}

const fn blocks(stage: OptionsStage) -> Option<u8> {
    match stage {
        OptionsStage::DissolvingOut(dissolving) | OptionsStage::DissolvingIn(dissolving) => {
            Some(dissolving.blocks.get())
        }
        OptionsStage::Loading(_)
        | OptionsStage::Brightening(_)
        | OptionsStage::Choosing(_)
        | OptionsStage::Special(_)
        | OptionsStage::Leaving { .. }
        | OptionsStage::Returning(_)
        | OptionsStage::HandedOn(_) => None,
    }
}
