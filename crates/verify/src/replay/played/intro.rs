use super::ReplaySpan;
use crate::replay::played::ReplayStop;
use flow::modes::OpeningMusicState;
pub(crate) mod delivery;
pub(crate) mod indexed;

use super::platform::{Controller, is_finished, is_polled};
use super::{Report, Stop, halted, rows::Rows, word};
use crate::replay::compare::{Observation, ObservationLanes};
use crate::replay::music_request::{self, QueueCommand};
use crate::replay::readers::ExpectedCut;
use crate::replay::{data_failure, result::Outcome};
use crate::source::{self, WramByte, WramWord};
use core::num::Wrapping;
use game::ModeState;
use game::production::played::intro::{self, FightInput, ScriptCut, ScriptTurn};
use game::production::{self, Production, SceneContent, SceneFrame, SceneOutputs};
use import::intro::{ListPlaces, Places};
use oracle_record::FrameRecord;
use render::light::{FadeCount, Level, ScreenLight};
use render::{Colour, Palette};
use scenes::intro::state::{
    Baby, BabyScript, Caret, ClickTurn, ColourSet, EyesScript, FadingColour, FadingColours,
    FightVisibility, Glow, Glows, IntroStage, IntroState, PageScript, Pan, ScriptPlace, Shows,
    StageWait, TextPlace,
};
use scenes::intro::{
    FightReply, FlashbackRequest, IntroContent, IntroEvent, IntroReport, Language, PictureLayout,
    RETURNED_EQUIPMENT, Rules, TextTiles,
};
use std::ops::{ControlFlow, RangeInclusive};
use std::path::{Path, PathBuf};
use types::program::{At, Cursor, Frames, Step, StepIndex, Times};
use types::{Pair, Px};

pub(crate) const OPENING_MASKED: &[&str] = &[
    "opening art, text on the first page and eyes (E2)",
    "opening and first-page colours during setup (T1)",
    "the opening caret (E1)",
    "scroll and layering during the opening (E3, E4)",
    "Samus, the room and colour effects before the encounter on Zebes",
];

pub(crate) const MASKED: &[&str] = &[
    "last-page art, eyes and lettering (E2)",
    "the baby and the caret on the last page (E1)",
    "the colour blend's bands while a dissolve runs (E3)",
    "layer blending on the last page (E3)",
];

const SEED_HELD: &[&str] = &[
    "the Intro stage at entry and, for a later start, the page, dissolve, colours, picture height, baby, eyes, caret, glows, click timing and brightness",
    "the music request queue at the seed and the language from the options",
    "the pad as the game last latched it, which the movie's presses follow",
];

const LAST_PAGES_HELD: &[&str] = &[
    super::start::ROOM_GOAL,
    "the last pages' stage, scripts, colours, brightness, and options language",
    "the pad latch, music request queue, both frame counts and the random sequence",
    "Samus's health, the player's saved item bindings, shot charge and room quake",
];

const BORROWED: &[&str] = &[
    super::FINISHED,
    super::POLLS,
    "lag: when a music set upload can return",
];
const FLASHBACK: &str = "Zebes encounter: the independently located expiry of its explosion hold";
const DISCOVERY: &str = "Discovery's page change in a seeded delivery scene";

pub(crate) const FLASHBACK_MASKED: &[&str] = &[
    "Zebes room play: demo, collision, movement, equipment, weapons and encounter",
    "the encounter's camera shake, palette effects, sprites, backgrounds and layer composition",
];

fn fight_reply(began: &FrameRecord, current: &FrameRecord) -> Result<FightReply, Outcome> {
    const CALLBACK: WramWord = WramWord {
        name: "ZEBES_BOSS_CALLBACK",
        offset: 0x1b3d,
    };
    const ELAPSED: WramWord = WramWord {
        name: "ZEBES_BOSS_EXPLOSION_HOLD",
        offset: 0x1b7d,
    };
    let ready = word(&began.wram, CALLBACK)? == 0xb80f
        && word(&began.wram, ELAPSED)? == 127
        && word(&current.wram, CALLBACK)? == 0xb82e
        && word(&current.wram, ELAPSED)? == 128;
    Ok(if ready {
        FightReply::ReadyToReturn
    } else {
        FightReply::Fighting
    })
}

const RULES: Rules = Rules::REFERENCE;

const INTRO: u16 = 0x1e;
const BEGINS: u16 = 0xa395;
const TO_SCENE: u16 = 0xb2d2;
const SHOWN: u16 = 0xa391;
pub(crate) fn intro_mode(
    wram: &[u8],
) -> Result<Option<game::production::played::front_end::Mode>, Outcome> {
    use game::production::played::front_end::Mode;
    Ok(match word(wram, source::GAME_STATE)? {
        INTRO => Some(Mode::Intro),
        _ => None,
    })
}

pub(crate) fn waiting_room(
    wram: &[u8],
) -> Result<Option<game::production::played::intro_rooms::RoomStart>, Outcome> {
    use game::production::played::intro_rooms::RoomStart;
    Ok(match active_script(wram)?.and_then(script_stage) {
        Some(IntroStage::PageOneWaits) => Some(RoomStart::Fight),
        Some(IntroStage::PageTwoWaits) => Some(RoomStart::Discovery),
        _ => None,
    })
}

fn active_script(wram: &[u8]) -> Result<Option<u16>, Outcome> {
    match intro_mode(wram)? {
        Some(_) => word(wram, source::CINEMATIC_ACTIVE).map(Some),
        None => Ok(None),
    }
}

const LANGUAGE: WramWord = WramWord {
    name: "JAPANESE_TEXT",
    offset: 0x09e2,
};
const TO_SCENE_COUNT: WramWord = WramWord {
    name: "CINEMATIC_FUNCTION_TIMER",
    offset: 0x1a49,
};
const TO_TEXT_COUNT: WramWord = WramWord {
    name: "INTRO_CROSS_FADE_TIMER",
    offset: 0x1a4b,
};
struct FadeChannel {
    level: WramWord,
    step: WramWord,
}

struct FadingComponent {
    level: u16,
    step: u16,
}

impl FadeChannel {
    fn read(&self, wram: &[u8], slot: u16) -> Result<FadingComponent, Outcome> {
        Ok(FadingComponent {
            level: table(wram, self.level, slot)?,
            step: table(wram, self.step, slot)?,
        })
    }
}

struct FadeChannels {
    red: FadeChannel,
    green: FadeChannel,
    blue: FadeChannel,
}

const FADE_CHANNELS: FadeChannels = FadeChannels {
    red: FadeChannel {
        level: WramWord {
            name: "INTRO_RED_LEVELS",
            offset: 0x2400,
        },
        step: WramWord {
            name: "INTRO_RED_STEPS",
            offset: 0x2a00,
        },
    },
    green: FadeChannel {
        level: WramWord {
            name: "INTRO_GREEN_LEVELS",
            offset: 0x2600,
        },
        step: WramWord {
            name: "INTRO_GREEN_STEPS",
            offset: 0x2c00,
        },
    },
    blue: FadeChannel {
        level: WramWord {
            name: "INTRO_BLUE_LEVELS",
            offset: 0x2800,
        },
        step: WramWord {
            name: "INTRO_BLUE_STEPS",
            offset: 0x2e00,
        },
    },
};
const SHOWN_COLOURS: WramWord = WramWord {
    name: "PALETTE_BUFFER",
    offset: 0xc000,
};
const BOSS_FLASH_TIMER: WramWord = WramWord {
    name: "ZEBES_BOSS_FLASH_TIMER",
    offset: 0x1add,
};
const FIGHT_VISIBILITY: WramWord = WramWord {
    name: "INTRO_FIGHT_VISIBILITY",
    offset: 0x1a57,
};
const HEIGHT: WramWord = WramWord {
    name: "CINEMATIC_BG1_Y",
    offset: 0x1997,
};
const BABY_X: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_X",
    offset: 0x1a99,
};
const BABY_Y: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_Y",
    offset: 0x1ab9,
};
const BABY_LIST: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_LIST",
    offset: 0x1b39,
};
const BABY_TIMER: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_TIMER",
    offset: 0x1b79,
};
const BABY_COUNT: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_LOOP",
    offset: 0x1b99,
};
const CARET_X: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_X",
    offset: 0x1a9b,
};
const CARET_Y: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_Y",
    offset: 0x1abb,
};
const CARET_LIST: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_LIST",
    offset: 0x1b3b,
};
const CARET_TIMER: WramWord = WramWord {
    name: "CINEMATIC_SPRITE_TIMER",
    offset: 0x1b7b,
};
const PAGE_LIST: WramWord = WramWord {
    name: "CINEMATIC_BG_LIST",
    offset: 0x19d1,
};
const PAGE_TIMER: WramWord = WramWord {
    name: "CINEMATIC_BG_TIMER",
    offset: 0x19e1,
};
const EYES_LIST: WramWord = WramWord {
    name: "CINEMATIC_BG_LIST",
    offset: 0x19d3,
};
const EYES_TIMER: WramWord = WramWord {
    name: "CINEMATIC_BG_TIMER",
    offset: 0x19e3,
};
const GLOW_SLOTS: u16 = 8;
const GLOW_POINTER: WramWord = WramWord {
    name: "INTRO_GLOW_POINTERS",
    offset: 0x19f7,
};
const GLOW_TIMER: WramWord = WramWord {
    name: "INTRO_GLOW_TIMERS",
    offset: 0x1a07,
};
const GLOW_COLUMN: WramWord = WramWord {
    name: "INTRO_GLOW_COLUMNS",
    offset: 0x1a17,
};
const GLOW_ROW: WramWord = WramWord {
    name: "INTRO_GLOW_ROWS",
    offset: 0x1a27,
};
const GLOW_PALETTE: WramWord = WramWord {
    name: "INTRO_GLOW_PALETTES",
    offset: 0x1a37,
};
const GLOW_SET_SHIFT: u32 = 10;
const CLICK_TURN: WramWord = WramWord {
    name: "INTRO_CLICK_TURN",
    offset: 0x1ba1,
};
const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0f;
const FADE_COUNT: WramWord = WramWord {
    name: "SCREEN_FADE_COUNTER",
    offset: 0x0725,
};
const SLOW_FADE_COUNT: WramByte = WramByte {
    name: "SCREEN_FADE_DELAY",
    offset: 0x0723,
};
const CLICK_QUEUE: WramByte = WramByte {
    name: "SOUND_LIB3_QUEUE_NEXT",
    offset: 0x0648,
};
const QUEUE_ENTRIES: u8 = 0x0f;
const BINDINGS: WramWord = WramWord {
    name: "BUTTON_BINDINGS",
    offset: 0x09b2,
};
const SAVED_BINDINGS: WramWord = WramWord {
    name: "SAVED_BUTTON_BINDINGS",
    offset: 0x0d82,
};
const BINDING_COUNT: u16 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Opening,
    Flashback,
    Delivery,
    LastPages,
}

pub(crate) fn starts(wram: &[u8]) -> Result<Option<Part>, Outcome> {
    Ok(match active_script(wram)? {
        Some(BEGINS) => Some(Part::Opening),
        Some(TO_SCENE) => Some(Part::LastPages),
        Some(_) | None => None,
    })
}

#[derive(Clone)]
pub(crate) struct Scenes {
    pub(crate) content: IntroContent,
    reading: Reading,
}

impl Scenes {
    pub(crate) fn import(rom: &Path, part: Part) -> Result<Self, Outcome> {
        let image = crate::replay::cartridge::open(rom)?;
        let crate::replay::cartridge::ContentWithPlaces { assets, places } =
            crate::replay::cartridge::with_places(&image)?;
        Ok(Self::from_import(&assets, places.intro, part))
    }

    pub(crate) fn from_import(assets: &data::assets::Content, places: Places, part: Part) -> Self {
        let content = assets.scenes.intro.scene.clone();
        Self {
            reading: Reading {
                places,
                repeat_times: repeat_times(&content),
                part,
                page_five: PageFive::Waiting,
                fight: Flashback::BeforeReturn,
                previous_flashback: None,
            },
            content,
        }
    }

    #[cfg(test)]
    pub(crate) fn page_two_seed(&mut self, record: &FrameRecord) -> Result<intro::State, Outcome> {
        self.reading.page_seed(record, IntroStage::PageTwoWaits)
    }

    pub(crate) fn compared(
        &mut self,
        current: &FrameRecord,
        state: &intro::State,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        if !is_finished(current) || state.intro.stage == IntroStage::Begins {
            not_begun(current, state)
        } else {
            self.begun(current, state)
        }
    }

    fn begun(
        &mut self,
        current: &FrameRecord,
        state: &intro::State,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        self.reading.advance_part(&current.wram)?;
        let recorded = self.reading.state(&current.wram)?;
        let expected = observations(&View {
            part: self.reading.part,
            state: recorded,
            colours: shown(&current.wram)?,
        })?;
        let actual = observations(&View {
            part: self.reading.part,
            state: state.intro.clone(),
            colours: state.colours.clone(),
        })?;
        Ok(ObservationLanes { expected, actual })
    }
}

fn not_begun(
    current: &FrameRecord,
    state: &intro::State,
) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
    let mut expected = brightness(brightness_of(&current.wram)?)?;
    let mut actual = brightness(state.intro.brightness)?;
    if is_finished(current) {
        let function = word(&current.wram, source::CINEMATIC_ACTIVE)?;
        expected.push(Observation::encoded(
            "intro.stage",
            &script_stage(function),
        )?);
        actual.push(Observation::encoded(
            "intro.stage",
            &Some(state.intro.stage),
        )?);
    }
    Ok(ObservationLanes { expected, actual })
}

const fn script_stage(function: u16) -> Option<IntroStage> {
    match function {
        BEGINS => Some(IntroStage::Begins),
        0xa5a7 => Some(IntroStage::OpeningLoads),
        0xa5bd => Some(IntroStage::OpeningBrightens),
        0xa5f8 => Some(IntroStage::OpeningPause),
        0xa613 => Some(IntroStage::FirstTune),
        0xa639 => Some(IntroStage::SecondTuneLoads),
        0xa64c => Some(IntroStage::SecondTune),
        0xa663 => Some(IntroStage::OpeningDarkens),
        0xa66f => Some(IntroStage::PageOneReady),
        0xa82b => Some(IntroStage::PageOneLoads),
        0xa84a => Some(IntroStage::PageOneBrightens),
        0xaeb8 => Some(IntroStage::PageOneWaits),
        0xb250 => Some(IntroStage::IntoFight),
        0xb35f => Some(IntroStage::PageTwoPending),
        0xb3f4 => Some(IntroStage::OutOfFight),
        0xaf6c => Some(IntroStage::PageTwoWaits),
        TO_SCENE => Some(IntroStage::ToScene),
        0xb392 => Some(IntroStage::ToPageFive),
        0xb458 => Some(IntroStage::ToText),
        0xb1da => Some(IntroStage::WaitingForPress),
        0xa390 => Some(IntroStage::Text),
        0xb72f => Some(IntroStage::FadingOut),
        0xbca0 => Some(IntroStage::Done),
        _ => None,
    }
}

pub(super) struct Origin {
    pub(super) span: ReplaySpan,
    pub(super) seed: FrameRecord,
}

pub(super) fn play(
    rows: &mut Rows,
    rom: &Path,
    part: Part,
    Origin { span, seed }: Origin,
) -> Result<Report, Outcome> {
    let scenes = Scenes::import(rom, part)?;
    let seed_held = if part == Part::LastPages {
        LAST_PAGES_HELD
    } else {
        SEED_HELD
    };
    let report_seed = span.report_seed(seed_held);
    let ReplayStop { held, stop } = match opened(scenes, part, &seed, span.start) {
        ControlFlow::Continue(Opened { run, controller }) => through(
            run,
            rows,
            rom,
            Playback {
                seed,
                cuts: span.following(),
                controller,
            },
        ),
        ControlFlow::Break(stopped) => stopped,
    }?;
    Ok(rows.report(report_seed, held, stop))
}

struct Opened {
    run: Run,
    controller: Controller,
}

fn opened(
    Scenes {
        content,
        mut reading,
    }: Scenes,
    part: Part,
    seed: &FrameRecord,
    start: u64,
) -> ControlFlow<Result<ReplayStop, Outcome>, Opened> {
    let state = refused_at(start, admitted(&mut reading, part, seed))?;
    let controller = refused_at(start, Controller::seeded(&seed.wram))?;
    let script = halted(playback(state, seed))?;
    match Run::admit(script, content, reading, start) {
        Ok(run) => ControlFlow::Continue(Opened { run, controller }),
        Err(outcome) => ControlFlow::Break(Ok(ReplayStop::refused(0, outcome))),
    }
}

fn refused_at<T>(
    start: u64,
    result: Result<T, Outcome>,
) -> ControlFlow<Result<ReplayStop, Outcome>, T> {
    match result {
        Ok(value) => ControlFlow::Continue(value),
        Err(outcome) => ControlFlow::Break(Ok(ReplayStop::refused(0, super::at(start, outcome)))),
    }
}

fn admitted(
    reading: &mut Reading,
    part: Part,
    seed: &FrameRecord,
) -> Result<intro::State, Outcome> {
    let selected_language = match word(&seed.wram, LANGUAGE)? {
        0 => Language::English,
        _ => Language::Japanese,
    };
    match part {
        Part::Opening => intro::begins(selected_language).map_err(japanese),
        Part::Flashback | Part::Delivery | Part::LastPages => {
            let state = reading.state(&seed.wram)?;
            intro::admit(selected_language, state, shown(&seed.wram)?).map_err(japanese)
        }
    }
}

fn japanese<Fault>(_: Fault) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: "the intro's Japanese pages".into(),
    }
}

struct Playback {
    seed: FrameRecord,
    cuts: RangeInclusive<u64>,
    controller: Controller,
}

fn admit_intro(rows: &mut Rows, part: Part, current: &FrameRecord) {
    let masked = match part {
        Part::Opening => OPENING_MASKED,
        Part::LastPages => MASKED,
        Part::Delivery | Part::Flashback => FLASHBACK_MASKED,
    };
    rows.admit(BORROWED, masked);
    if is_finished(current) {
        match part {
            Part::Flashback => rows.admit(&[FLASHBACK], &[]),
            Part::Delivery => rows.admit(&[DISCOVERY], &[]),
            Part::Opening | Part::LastPages => {}
        }
    }
}

fn through(
    run: Run,
    rows: &mut Rows,
    rom: &Path,
    Playback {
        seed,
        cuts,
        controller,
    }: Playback,
) -> Result<ReplayStop, Outcome> {
    let timing = rows.witnesses()?.front_end()?.clone();
    let last_pages = LastPages::seeded(run.reading.part, &seed)?;
    let &end = cuts.end();
    let walk = IntroCuts {
        run,
        timing,
        rom: rom.to_path_buf(),
        end,
    };
    let seeded = Progress {
        held: 0,
        previous: seed.clone(),
        began: seed,
        controller,
        last_pages,
    };
    walk.walk(rows, cuts, seeded)
}

struct Progress {
    held: u64,
    previous: FrameRecord,
    began: FrameRecord,
    controller: Controller,
    last_pages: Option<LastPages>,
}

impl Progress {
    fn held_cut(self, current: FrameRecord) -> Self {
        Self {
            held: self.held.saturating_add(1),
            began: if is_finished(&current) {
                current.clone()
            } else {
                self.began
            },
            previous: current,
            ..self
        }
    }
}

struct IntroCuts {
    run: Run,
    timing: super::witnesses::FrontEnd,
    rom: PathBuf,
    end: u64,
}

impl IntroCuts {
    fn walk(
        mut self,
        rows: &mut Rows,
        cuts: RangeInclusive<u64>,
        seeded: Progress,
    ) -> Result<ReplayStop, Outcome> {
        match cuts
            .into_iter()
            .try_fold(seeded, |progress, cut| self.cut(rows, progress, cut))
        {
            ControlFlow::Continue(Progress { held, .. }) => Ok(ReplayStop {
                held,
                stop: Stop::End,
            }),
            ControlFlow::Break(stopped) => stopped,
        }
    }

    fn cut(
        &mut self,
        rows: &mut Rows,
        before: Progress,
        cut: u64,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, Progress> {
        let current = self.played(rows, &before, cut)?;
        let mut progress = Progress {
            controller: before.controller.read(&current),
            ..before
        };
        let held = progress.held;
        checked_pages(progress.last_pages.as_mut(), &current, cut, held)?;
        let leaving = progress
            .last_pages
            .as_ref()
            .filter(|_| cut < self.end)
            .map(|pages| self.run.departure(cut, pages, progress.controller))
            .transpose();
        match halted(leaving)?.flatten() {
            Some(next) => ControlFlow::Break(
                super::flight::through(
                    next,
                    rows,
                    &self.rom,
                    super::rows::SeededCuts {
                        seed: current,
                        cuts: cut.saturating_add(1)..=self.end,
                    },
                )
                .map(|ReplayStop { held: more, stop }| ReplayStop {
                    held: held.saturating_add(1).saturating_add(more),
                    stop,
                }),
            ),
            None => ControlFlow::Continue(progress.held_cut(current)),
        }
    }

    fn played(
        &mut self,
        rows: &mut Rows,
        progress: &Progress,
        cut: u64,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, FrameRecord> {
        let current = halted(rows.joined(cut, &progress.previous))?;
        if progress.last_pages.is_some()
            && halted(super::flight::start(&progress.previous.wram))?
                == super::flight::Start::Begins
        {
            ControlFlow::Break(Ok(ReplayStop::refused(
                progress.held,
                Outcome::Difference {
                    cut,
                    field: "flight.active".into(),
                },
            )))
        } else {
            ControlFlow::Continue(())
        }?;
        admit_intro(rows, self.run.reading.part, &current);
        let input = InputCut {
            controller: progress.controller,
            began: &progress.began,
            previous: &progress.previous,
            current: &current,
        };
        let super::rows::RowLocation {
            row,
            local_cut: local,
        } = halted(rows.place(cut))?;
        let stepped = self.run.step(input, cut, self.timing.load(&row, local));
        ReplayStop::refuse_on(
            progress.held,
            stepped.map_err(|outcome| super::at(cut, outcome)),
        )?;
        ControlFlow::Continue(current)
    }
}

struct LastPages {
    frame: game::production::played::frame::State,
    arrival: game::production::flight_admission::ArrivalCarry,
    input: super::start::ArrivalInputs,
    goal: Box<render::Palette>,
}

impl LastPages {
    fn seeded(part: Part, seed: &FrameRecord) -> Result<Option<Self>, Outcome> {
        if part == Part::LastPages {
            Ok(Some(Self {
                frame: super::frame::seed(&seed.wram)?,
                arrival: super::start::arrival(&seed.wram)?,
                input: super::start::ArrivalInputs::last_pages(&seed.wram)?,
                goal: Box::new(super::colours::goal(&seed.wram)?),
            }))
        } else {
            Ok(None)
        }
    }

    fn advance(
        &mut self,
        current: &FrameRecord,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        use rooms::doors::PassageWork;
        let work = if is_finished(current) {
            PassageWork::Ready
        } else {
            PassageWork::Pending
        };
        self.frame = self.frame.after_intro_frame(work);
        let expected = super::frame::expected(&current.wram)?;
        let actual = super::frame::actual(self.frame);
        Ok(match work {
            PassageWork::Ready => {
                let recorded_random = super::frame::random(&current.wram)?;
                ObservationLanes {
                    expected: expected
                        .into_iter()
                        .chain([super::frame::random_observation(recorded_random)])
                        .collect(),
                    actual: actual
                        .into_iter()
                        .chain([super::frame::random_observation(self.frame.random)])
                        .collect(),
                }
            }
            PassageWork::Pending => ObservationLanes {
                expected: Vec::from(expected),
                actual: Vec::from(actual),
            },
        })
    }

    fn departure(
        &self,
        intro: &intro::Playback<OpeningMusicState>,
        controller: Controller,
    ) -> Departure<OpeningMusicState> {
        Departure {
            intro: intro.clone(),
            frame: self.frame,
            controller,
            arrival: self.arrival,
            goal: self.goal.clone(),
            input: self.input,
        }
    }
}

fn checked_pages(
    last_pages: Option<&mut LastPages>,
    current: &FrameRecord,
    cut: u64,
    held: u64,
) -> ControlFlow<Result<ReplayStop, Outcome>> {
    let fields = last_pages.map(|pages| pages.advance(current)).transpose();
    match halted(fields)? {
        Some(ObservationLanes { expected, actual }) => {
            ReplayStop::refuse_on(held, crate::replay::compared(cut, &expected, &actual))
        }
        None => ControlFlow::Continue(()),
    }
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Departure<Opening> {
    pub(crate) intro: intro::Playback<Opening>,
    pub(crate) frame: game::production::played::frame::State,
    pub(crate) controller: Controller,
    pub(crate) arrival: game::production::flight_admission::ArrivalCarry,
    pub(crate) goal: Box<render::Palette>,
    pub(crate) input: super::start::ArrivalInputs,
}

impl Departure<OpeningMusicState> {
    pub(crate) fn continue_flight(
        self,
        journey: game::production::played::flight::Journey,
        cut: u64,
    ) -> Result<super::flight::Continuation, Outcome> {
        let restored = self.restore_flight(cut)?;
        restored.resumed_flight(journey, cut)
    }

    fn restore_flight(&self, cut: u64) -> Result<Self, Outcome> {
        super::flight::restored::<_, Departure<flow::modes::SavedOpeningMusic>>(
            self,
            cut,
            "intro departure checkpoint",
            |saved| {
                Ok(Self {
                    intro: saved
                        .intro
                        .restore_music(&music_request::bank()?)
                        .map_err(|_| data_failure(Some(cut), "intro departure music"))?,
                    frame: saved.frame,
                    controller: saved.controller,
                    arrival: saved.arrival,
                    goal: saved.goal,
                    input: saved.input,
                })
            },
        )
    }
    fn resumed_flight(
        self,
        journey: game::production::played::flight::Journey,
        cut: u64,
    ) -> Result<super::flight::Continuation, Outcome> {
        let restored = self;
        let resumed = game::production::played::flight::Journey::after_intro(&restored.intro.scene)
            .filter(|&after| after == journey)
            .ok_or(Outcome::CheckpointFailure { cut })?;
        Ok(super::flight::Continuation {
            owners: game::production::flight_admission::Continuation {
                journey: resumed,
                effects: super::flight::initial_effects(),
                arrival: restored.arrival,
                palette: render::Palette::BLACK,
                sprites: None,
                goal: game::production::flight_admission::RoomGoal::Seeded(restored.goal),
                opening: restored.intro.opening,
            },
            frame: restored.frame,
            controller: restored.controller,
            input: restored.input,
        })
    }
}

fn playback(
    scene: intro::State,
    seed: &FrameRecord,
) -> Result<intro::Playback<OpeningMusicState>, Outcome> {
    Ok(intro::Playback::new(
        scene,
        music_request::seed(seed, flow::modes::Mode::Intro)?,
    ))
}

struct Run {
    selected: Production,
    independently_admitted: Production,
    reading: Reading,
}

impl Run {
    fn admit(
        state: intro::Playback<OpeningMusicState>,
        content: IntroContent,
        reading: Reading,
        cut: u64,
    ) -> Result<Self, Outcome> {
        let model = ModeState::Intro(game::IntroState::Script(Box::new(state)));
        let scene = SceneContent::Intro(Box::new(content), Box::new(music_request::bank()?));
        let rules = production::Rules {
            intro: RULES,
            ..production::Rules::default()
        };
        let refuse = |fault| data_failure(Some(cut), &crate::replay::failure_text(&fault));
        let independently_admitted =
            Production::admit_scene(model.clone(), scene.clone(), rules.clone()).map_err(refuse)?;
        let selected = Production::admit_scene(model, scene, rules).map_err(refuse)?;
        Ok(Self {
            selected,
            independently_admitted,
            reading,
        })
    }

    fn intro(&self, cut: u64) -> Result<&intro::Playback<OpeningMusicState>, Outcome> {
        let Some(ModeState::Intro(game::IntroState::Script(state))) = self.selected.mode() else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        Ok(state)
    }

    fn departure(
        &self,
        cut: u64,
        pages: &LastPages,
        controller: Controller,
    ) -> Result<Option<super::flight::Continuation>, Outcome> {
        let intro = self.intro(cut)?;
        match game::production::played::flight::Journey::after_intro(&intro.scene) {
            Some(journey) => pages
                .departure(intro, controller)
                .continue_flight(journey, cut)
                .map(Some),
            None => Ok(None),
        }
    }

    fn advance_restored(
        &mut self,
        selected: production::FrameInput<'_>,
        cut: u64,
    ) -> Result<production::Bus, Outcome> {
        let checkpoint = self
            .selected
            .save()
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        let mut restored = self
            .independently_admitted
            .restore_from(&checkpoint)
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        let report = self
            .selected
            .advance(selected)
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played frame {}", crate::replay::failure_text(&fault)),
            })?;
        let replayed = restored
            .advance(selected)
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        if replayed != report || restored != self.selected {
            Err(Outcome::CheckpointFailure { cut })
        } else {
            Ok(report)
        }
    }

    fn step(
        &mut self,
        input: InputCut<'_>,
        cut: u64,
        load: flow::modes::MusicLoadTiming,
    ) -> Result<(), Outcome> {
        let part = self.reading.part;
        let turn = frame_input(part, input)?;
        let report =
            self.advance_restored(SceneFrame::Intro(ScriptCut { turn, load }).into(), cut)?;
        let Some(SceneOutputs::Intro(intro_report)) = report.scene else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        let Some(SceneContent::Intro(content, _)) = &self.selected.content().scene else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        let expected = self.reading.expected(input.began, input.current, content)?;
        let playback = self.intro(cut)?;
        let music = playback.opening.music();
        music_request::compare(input.current, cut, music, &music.reply())?;
        let IntroObservations {
            semantics: mut actual,
            outputs,
        } = actual(part, &playback.scene, intro_report.as_deref())?;
        actual.extend(outputs);
        crate::replay::compared(cut, &expected.fields, &actual)
    }
}

#[derive(Clone, Copy)]
struct InputCut<'a> {
    controller: Controller,
    began: &'a FrameRecord,
    previous: &'a FrameRecord,
    current: &'a FrameRecord,
}

fn frame_input(
    part: Part,
    InputCut {
        controller,
        began,
        previous,
        current,
    }: InputCut<'_>,
) -> Result<ScriptTurn, Outcome> {
    if is_polled(previous) && word(&previous.wram, source::JOYPAD1_LASTKEYS)? != controller.held {
        Err(data_failure(None, "played pad alignment"))
    } else {
        Ok(())
    }?;
    let fight = if is_finished(current) {
        finished_fight(part, began, current)?
    } else {
        FightInput::Integrated
    };
    Ok(ScriptTurn::Frame(
        super::screens::frame_end(current, controller),
        fight,
    ))
}

fn finished_fight(
    part: Part,
    began: &FrameRecord,
    current: &FrameRecord,
) -> Result<FightInput, Outcome> {
    Ok(match part {
        Part::Flashback => FightInput::Scoped(fight_reply(began, current)?),
        Part::Delivery => FightInput::ScopedScene(delivery::reply(began, current)?),
        Part::Opening | Part::LastPages => FightInput::Integrated,
    })
}

struct IntroObservations {
    semantics: Vec<Observation>,
    outputs: Vec<Observation>,
}

impl IntroObservations {
    fn lag(part: Part, light: ScreenLight) -> Result<Self, Outcome> {
        let semantics = brightness(light)?;
        let outputs = if part == Part::Flashback {
            Vec::from([CutEnd::Unfinished.observation()?])
        } else {
            Vec::new()
        };
        Ok(Self { semantics, outputs })
    }
}

fn actual(
    part: Part,
    state: &intro::State,
    report: Option<&IntroReport>,
) -> Result<IntroObservations, Outcome> {
    match report {
        Some(observed) => actual_finished(part, state, observed),
        None => IntroObservations::lag(part, state.intro.brightness),
    }
}

fn actual_finished(
    part: Part,
    state: &intro::State,
    observed: &IntroReport,
) -> Result<IntroObservations, Outcome> {
    let semantics = observations(&View {
        part,
        state: state.intro.clone(),
        colours: state.colours.clone(),
    })?;
    let outputs = Reported::from_report(observed)?;
    let mut observations = outputs.observations()?;
    if part == Part::Flashback {
        observations.extend([
            CutEnd::Finished.observation()?,
            event_observation(&observed.events)?,
            PalettePublication::of(observed.colours.as_ref()).observation()?,
        ]);
        if let Some(palette) = &observed.colours {
            observations
                .extend(PaletteRows::PUBLISHED.map(|rows| published_palette(palette, rows)));
        }
    }
    Ok(IntroObservations {
        semantics,
        outputs: observations,
    })
}

fn event_observation(events: &[IntroEvent]) -> Result<Observation, Outcome> {
    let observed_events: Vec<&IntroEvent> = events
        .iter()
        .filter(|event| !matches!(event, IntroEvent::Effect(_) | IntroEvent::EquipmentSet(_)))
        .collect();
    Observation::encoded("intro.events", &observed_events)
}

#[derive(serde::Serialize)]
enum CutEnd {
    Unfinished,
    Finished,
}

impl CutEnd {
    fn observation(&self) -> Result<Observation, Outcome> {
        Observation::encoded("intro.frame-finished", self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum PalettePublication {
    Held,
    Published,
}

impl PalettePublication {
    const fn of(palette: Option<&Palette>) -> Self {
        match palette {
            Some(_) => Self::Published,
            None => Self::Held,
        }
    }

    fn observation(self) -> Result<Observation, Outcome> {
        Observation::encoded("intro.palette-published", &self)
    }
}

#[derive(Clone, Copy)]
enum PaletteRows {
    Main,
    SpriteSeven,
}

impl PaletteRows {
    const PUBLISHED: [Self; 2] = [Self::Main, Self::SpriteSeven];
}

struct PaletteWindow {
    slots: std::ops::Range<usize>,
    field: String,
}

fn published_palette(Palette(palette): &Palette, rows: PaletteRows) -> Observation {
    let PaletteWindow { slots, field } = match rows {
        PaletteRows::Main => PaletteWindow {
            slots: 0..240,
            field: "intro.palette".into(),
        },
        PaletteRows::SpriteSeven => PaletteWindow {
            slots: 240..256,
            field: "intro.palette-sprite7".into(),
        },
    };
    Observation {
        field,
        bytes: slots
            .filter(|&slot| super::colours::is_slot_shown(slot))
            .filter_map(|slot| palette.get(slot))
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect(),
    }
}

pub(super) fn suit_tint(record: &FrameRecord, Palette(shown): &Palette) -> Result<(), Outcome> {
    use crate::replay::sprites::SpritePicture;
    use game::state::video::Layer;
    const SUIT: std::ops::Range<usize> = 192..208;
    let display = crate::ppu::registers(&record.ppu);
    let missing = || data_failure(Some(record.index), "Intro fight suit drawing");
    if !super::cinematic::is_lit(&display) || !display.main_screen.contains(Layer::Objects) {
        Err(missing())
    } else {
        Ok(())
    }?;
    let picture = SpritePicture::published(&record.oam, &display)?;
    let ink = picture.ink(&record.vram)?;
    let mut suit = ink
        .iter()
        .map(|point| point.slot)
        .filter(|slot| SUIT.contains(slot))
        .peekable();
    let _ = suit.peek().ok_or_else(missing)?;
    for slot in suit {
        let rgb = record.cgram.get(slot).ok_or_else(missing)?;
        if shown.get(slot).copied().map(u16::from) == Some(rgb & 0x7fff) {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut: record.index,
                field: "intro.suit-tint".into(),
            })
        }?;
    }
    Ok(())
}

pub(crate) fn flashback_composite_row(
    current: &FrameRecord,
    colours: &Palette,
) -> Result<crate::replay::compare::ObservationLanes<crate::replay::compare::Observation>, Outcome>
{
    crate::replay::flashback::composite_colours(current, colours, "intro.flashback-sprite7")
}

fn count(report: &IntroReport, event: IntroEvent) -> Result<i64, Outcome> {
    i64::try_from(report.events.iter().filter(|&&of| of == event).count())
        .map_err(|_| data_failure(None, "intro event count"))
}

fn repeat_times(content: &IntroContent) -> Option<u16> {
    content.baby[BabyScript::Examination]
        .steps()
        .iter()
        .find_map(|step| match step {
            Step::Repeat { times, .. } => Some(times.get()),
            Step::Show { .. }
            | Step::Goto(_)
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        })
}

fn caret_visibility(state: &IntroState, content: &IntroContent) -> CaretVisibility {
    let picture = state
        .caret
        .and_then(|caret| content.caret[caret.script.script].showing(caret.script.cursor));
    if matches!(picture, Some(Shows::Image(_))) {
        CaretVisibility::Shown
    } else {
        CaretVisibility::Hidden
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PageFive {
    Waiting,
    Begun,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flashback {
    BeforeReturn,
    Returned,
}

#[derive(Clone)]
pub(crate) struct Reading {
    places: Places,
    repeat_times: Option<u16>,
    part: Part,
    page_five: PageFive,
    fight: Flashback,
    previous_flashback: Option<FlashbackCut>,
}

impl Reading {
    fn advance_part(&mut self, wram: &[u8]) -> Result<(), Outcome> {
        self.part = delivery::next_part(self.part, wram)?;
        Ok(())
    }

    fn page_seed(
        &mut self,
        record: &FrameRecord,
        page: IntroStage,
    ) -> Result<intro::State, Outcome> {
        if !is_finished(record)
            || intro_mode(&record.wram)?.is_none()
            || word(&record.wram, LANGUAGE)? != 0
        {
            Err(data_failure(None, "finished English intro seed"))
        } else {
            Ok(())
        }?;
        let state = self.state(&record.wram)?;
        if state.stage == page {
            Ok(())
        } else {
            Err(data_failure(
                None,
                "intro seed at the required waiting page",
            ))
        }?;
        intro::admit(Language::English, state, shown(&record.wram)?)
            .map_err(|_| data_failure(None, "indexed intro admission"))
    }

    fn expected(
        &mut self,
        began: &FrameRecord,
        current: &FrameRecord,
        content: &IntroContent,
    ) -> Result<ExpectedCut, Outcome> {
        let IntroObservations { semantics, outputs } = if is_finished(current) {
            self.expected_finished(began, current, content)?
        } else {
            IntroObservations::lag(self.part, brightness_of(&current.wram)?)?
        };
        Ok(ExpectedCut {
            fields: semantics.iter().chain(&outputs).cloned().collect(),
            semantic_count: semantics.len(),
            output_count: outputs.len(),
            semantics,
            replies: 0,
        })
    }

    fn expected_finished(
        &mut self,
        began: &FrameRecord,
        current: &FrameRecord,
        content: &IntroContent,
    ) -> Result<IntroObservations, Outcome> {
        let prior = self.previous_flashback;
        let state = self.state(&current.wram)?;
        let colours = shown(&current.wram)?;
        let semantics = observations(&View {
            part: self.part,
            state: state.clone(),
            colours: colours.clone(),
        })?;
        let mut outputs = Reported {
            caret: caret_visibility(&state, content),
            clicks: i64::from(clicks(began, current)?),
            music: music_requests(began, current)?,
            equipment: returned(began, current)?,
        }
        .observations()?;
        if self.part == Part::Flashback {
            outputs.extend(flashback_outputs(prior, &state, &colours, began)?);
        }
        Ok(IntroObservations { semantics, outputs })
    }

    fn state(&mut self, wram: &[u8]) -> Result<IntroState, Outcome> {
        let stage = if self.part == Part::Delivery {
            delivery::stage(wram)?
        } else {
            self.stage(wram)?
        };
        self.state_at(wram, stage)
    }

    const fn shown_stage(&self) -> IntroStage {
        match (self.part, self.fight, self.page_five) {
            (Part::Flashback, Flashback::BeforeReturn, _) => IntroStage::Fight,
            (Part::LastPages, _, PageFive::Waiting) => IntroStage::Scene,
            _ => IntroStage::Text,
        }
    }

    fn stage(&self, wram: &[u8]) -> Result<IntroStage, Outcome> {
        let function = word(wram, source::CINEMATIC_ACTIVE)?;
        match function {
            SHOWN => Ok(self.shown_stage()),
            unknown => {
                script_stage(unknown).ok_or_else(|| data_failure(None, "played intro stage"))
            }
        }
    }

    fn state_at(&mut self, wram: &[u8], stage: IntroStage) -> Result<IntroState, Outcome> {
        self.enter_stage(stage);
        let dissolve = word(wram, self.dissolve_register(stage))?;
        if matches!(self.part, Part::Flashback | Part::Delivery) {
            self.previous_flashback = Some(FlashbackCut {
                stage,
                count: dissolve,
            });
        }
        let wait = if is_waiting(stage) {
            StageWait::new(dissolve).ok_or_else(|| data_failure(None, "played intro wait"))?
        } else {
            StageWait::ZERO
        };
        let fade = fade_count(wram, stage)?;
        Ok(IntroState {
            stage,
            wait,
            colours: colours(wram)?,
            dissolve,
            pan: self.pan(wram)?,
            height: self.height(wram)?,
            fight: self.fight_visibility(wram)?,
            baby: match self.part {
                Part::Flashback => None,
                Part::Delivery => delivery::baby(self, wram, stage)?,
                Part::Opening | Part::LastPages => self.baby(wram)?,
            },
            page: self.page(wram)?,
            eyes: self.eyes(wram)?,
            caret: self.caret(wram)?,
            glows: glows(wram)?,
            click: click_turn(wram)?,
            brightness: brightness_of(wram)?,
            fade: FadeCount::new(fade).ok_or_else(|| data_failure(None, "played intro fade"))?,
        })
    }

    const fn enter_stage(&mut self, stage: IntroStage) {
        if matches!(stage, IntroStage::ToPageFive | IntroStage::ToText) {
            self.page_five = PageFive::Begun;
        }
        if matches!(
            stage,
            IntroStage::PageTwoPending | IntroStage::OutOfFight | IntroStage::PageTwoWaits
        ) {
            self.fight = Flashback::Returned;
        }
    }

    fn dissolve_register(&self, stage: IntroStage) -> WramWord {
        if (self.part == Part::Delivery && delivery::has_return_count(stage))
            || matches!(
                stage,
                IntroStage::ToText | IntroStage::OutOfFight | IntroStage::PageTwoWaits
            )
            || stage == IntroStage::Text && self.fight == Flashback::Returned
        {
            TO_TEXT_COUNT
        } else {
            TO_SCENE_COUNT
        }
    }

    fn pan(&self, wram: &[u8]) -> Result<Pan, Outcome> {
        if self.part == Part::Delivery {
            delivery::pan(wram)
        } else {
            Ok(Pan::AT_REST)
        }
    }

    fn height(&self, wram: &[u8]) -> Result<i16, Outcome> {
        if self.part == Part::Flashback {
            Ok(0)
        } else {
            Ok(word(wram, HEIGHT)?.cast_signed())
        }
    }

    fn fight_visibility(&self, wram: &[u8]) -> Result<FightVisibility, Outcome> {
        if self.part == Part::Flashback && word(wram, FIGHT_VISIBILITY)? != 0 {
            Ok(FightVisibility::InFront)
        } else {
            Ok(FightVisibility::Hidden)
        }
    }

    fn page(&self, wram: &[u8]) -> Result<Option<ScriptPlace<PageScript>>, Outcome> {
        script(
            wram,
            ScriptRegisters {
                list: PAGE_LIST,
                timer: PAGE_TIMER,
            },
            &self.places.pages,
        )
    }

    fn eyes(&self, wram: &[u8]) -> Result<Option<ScriptPlace<EyesScript>>, Outcome> {
        script(
            wram,
            ScriptRegisters {
                list: EYES_LIST,
                timer: EYES_TIMER,
            },
            &self.places.eyes,
        )
    }

    fn baby(&self, wram: &[u8]) -> Result<Option<Baby>, Outcome> {
        match word(wram, BABY_LIST)? {
            0 => Ok(None),
            list => self.listed_baby(wram, list).map(Some),
        }
    }

    fn listed_baby(&self, wram: &[u8], list: u16) -> Result<Baby, Outcome> {
        let count = word(wram, BABY_COUNT)?;
        Ok(Baby {
            place: Pair {
                x: Wrapping(word(wram, BABY_X)?),
                y: Wrapping(word(wram, BABY_Y)?),
            },
            script: ScriptPlace {
                script: self.places.baby.script(),
                cursor: Cursor {
                    at: step_at(&self.places.baby, list)?,
                    hold: hold(wram, BABY_TIMER)?,
                    counter: Times::new(count).filter(|_| Some(count) != self.repeat_times),
                },
            },
        })
    }

    fn caret(&self, wram: &[u8]) -> Result<Option<Caret>, Outcome> {
        let Some(script) = script(
            wram,
            ScriptRegisters {
                list: CARET_LIST,
                timer: CARET_TIMER,
            },
            &self.places.caret,
        )?
        else {
            return Ok(None);
        };
        Ok(Some(Caret {
            place: Pair {
                x: Wrapping(word(wram, CARET_X)?),
                y: Wrapping(word(wram, CARET_Y)?),
            },
            script,
        }))
    }
}

fn step_at<S>(places: &ListPlaces<S>, pointer: u16) -> Result<At, Outcome> {
    places
        .step_at(pointer)
        .ok_or_else(|| data_failure(None, "played intro list"))
}

fn hold(wram: &[u8], timer: WramWord) -> Result<Frames, Outcome> {
    Frames::new(word(wram, timer)?).ok_or_else(|| data_failure(None, "played intro hold"))
}

struct ScriptRegisters {
    list: WramWord,
    timer: WramWord,
}

fn fade_count(wram: &[u8], stage: IntroStage) -> Result<u16, Outcome> {
    if is_slow_fading(stage) {
        Ok(u16::from(
            SLOW_FADE_COUNT
                .read(wram)
                .map_err(|_| data_failure(None, SLOW_FADE_COUNT.name))?,
        ))
    } else {
        word(wram, FADE_COUNT)
    }
}

fn click_turn(wram: &[u8]) -> Result<ClickTurn, Outcome> {
    if word(wram, CLICK_TURN)? == 0 {
        Ok(ClickTurn::Off)
    } else {
        Ok(ClickTurn::On)
    }
}

fn script<S: Copy>(
    wram: &[u8],
    ScriptRegisters { list, timer }: ScriptRegisters,
    places: &[ListPlaces<S>],
) -> Result<Option<ScriptPlace<S>>, Outcome> {
    match word(wram, list)? {
        0 => Ok(None),
        pointer => {
            let (row, at) = places
                .iter()
                .find_map(|row| row.step_at(pointer).map(|at| (row, at)))
                .ok_or_else(|| data_failure(None, "played intro list"))?;
            Ok(Some(ScriptPlace {
                script: row.script(),
                cursor: Cursor {
                    at,
                    hold: hold(wram, timer)?,
                    counter: None,
                },
            }))
        }
    }
}

fn table(wram: &[u8], table: WramWord, index: u16) -> Result<u16, Outcome> {
    word(
        wram,
        WramWord {
            offset: table.offset.wrapping_add(index.wrapping_mul(2)),
            ..table
        },
    )
}

fn colours(wram: &[u8]) -> Result<FadingColours, Outcome> {
    let colours = (0..=u8::MAX)
        .map(|slot| fading_colour(wram, u16::from(slot)))
        .collect::<Result<Vec<FadingColour>, Outcome>>()?;
    FadingColours::try_from(colours).map_err(|_| data_failure(None, "played intro fade"))
}

fn fading_colour(wram: &[u8], index: u16) -> Result<FadingColour, Outcome> {
    use scenes::intro::state::FadeChannel;
    let FadeChannels { red, green, blue } = &FADE_CHANNELS;
    let r = red.read(wram, index)?;
    let g = green.read(wram, index)?;
    let b = blue.read(wram, index)?;
    Ok(FadingColour {
        red: FadeChannel::from_words(r.level, r.step),
        green: FadeChannel::from_words(g.level, g.step),
        blue: FadeChannel::from_words(b.level, b.step),
    })
}

fn shown(wram: &[u8]) -> Result<Palette, Outcome> {
    let colours = (0_u16..)
        .take(render::PALETTE_SLOTS)
        .map(|index| shown_colour(wram, index))
        .collect::<Result<Vec<Colour>, Outcome>>()?;
    Palette::try_from(colours).map_err(|_| data_failure(None, "played intro colours"))
}

fn shown_colour(wram: &[u8], index: u16) -> Result<Colour, Outcome> {
    Colour::new(table(wram, SHOWN_COLOURS, index)?)
        .ok_or_else(|| data_failure(None, "played intro colours"))
}

fn glows(wram: &[u8]) -> Result<Glows, Outcome> {
    let glows: Result<Vec<Glow>, Outcome> = (0..GLOW_SLOTS)
        .filter_map(|slot| read_glow(wram, slot).transpose())
        .collect();
    Glows::new(glows?).ok_or_else(|| data_failure(None, "played intro glow"))
}

fn read_glow(wram: &[u8], slot: u16) -> Result<Option<Glow>, Outcome> {
    let of = |at: WramWord| table(wram, at, slot);
    match of(GLOW_POINTER)? {
        0 => Ok(None),
        _ => {
            let set = u8::try_from(of(GLOW_PALETTE)? >> GLOW_SET_SHIFT)
                .ok()
                .and_then(ColourSet::new)
                .ok_or_else(|| data_failure(None, "played intro glow"))?;
            Ok(Some(Glow {
                at: TextPlace {
                    column: of(GLOW_COLUMN)?,
                    row: of(GLOW_ROW)?,
                },
                next: set,
                left: of(GLOW_TIMER)?,
            }))
        }
    }
}

fn brightness_of(wram: &[u8]) -> Result<ScreenLight, Outcome> {
    let display = source::REG_INIDISP
        .read(wram)
        .map_err(|_| data_failure(None, "played intro display"))?;
    let level =
        Level::new(display & LEVEL).ok_or_else(|| data_failure(None, "played intro display"))?;
    Ok(if display & BLANK == 0 {
        ScreenLight::Lit(level)
    } else {
        ScreenLight::Blank(level)
    })
}

fn clicks(began: &FrameRecord, current: &FrameRecord) -> Result<u8, Outcome> {
    let next = |record: &FrameRecord| {
        CLICK_QUEUE
            .read(&record.wram)
            .map_err(|_| data_failure(None, CLICK_QUEUE.name))
    };
    Ok(next(current)?.wrapping_sub(next(began)?) & QUEUE_ENTRIES)
}

fn music_requests(
    began: &FrameRecord,
    current: &FrameRecord,
) -> Result<Vec<QueueCommand>, Outcome> {
    QueueCommand::appended(&began.wram, &current.wram)
}

fn returned(began: &FrameRecord, current: &FrameRecord) -> Result<ReturnedEquipment, Outcome> {
    use types::supplies::Stock;

    let missiles = |record: &FrameRecord| -> Result<Stock, Outcome> {
        Ok(Stock {
            count: word(&record.wram, source::SAMUS_MISSILES)?,
            capacity: word(&record.wram, source::SAMUS_MAX_MISSILES)?,
        })
    };
    for binding in 0..BINDING_COUNT {
        if table(&current.wram, BINDINGS, binding)?
            != table(&current.wram, SAVED_BINDINGS, binding)?
        {
            return Ok(ReturnedEquipment::Unchanged);
        }
    }
    if missiles(began)? != Stock::EMPTY && missiles(current)? == Stock::EMPTY {
        Ok(ReturnedEquipment::Returned)
    } else {
        Ok(ReturnedEquipment::Unchanged)
    }
}

struct View {
    part: Part,
    state: IntroState,
    colours: Palette,
}

#[derive(serde::Serialize)]
enum CaretVisibility {
    Shown,
    Hidden,
}

#[derive(serde::Serialize)]
enum ReturnedEquipment {
    Returned,
    Unchanged,
}

struct Reported {
    caret: CaretVisibility,
    clicks: i64,
    music: Vec<QueueCommand>,
    equipment: ReturnedEquipment,
}

impl Reported {
    fn from_report(observed: &IntroReport) -> Result<Self, Outcome> {
        Ok(Self {
            caret: match observed.caret {
                Some(_) => CaretVisibility::Shown,
                None => CaretVisibility::Hidden,
            },
            clicks: count(
                observed,
                IntroEvent::Effect(sound::EffectOffer::usual(sound::CueId::IntroClick)),
            )?,
            music: Result::from_iter(observed.music.iter().map(QueueCommand::requested))?,
            equipment: if observed
                .events
                .contains(&IntroEvent::EquipmentSet(RETURNED_EQUIPMENT))
            {
                ReturnedEquipment::Returned
            } else {
                ReturnedEquipment::Unchanged
            },
        })
    }

    fn observations(self) -> Result<Vec<Observation>, Outcome> {
        Ok(Vec::from([
            Observation::encoded("intro.caret.shown", &self.caret)?,
            Observation::quantity("intro.clicks", self.clicks),
            Observation {
                field: "intro.music-requests".into(),
                bytes: self
                    .music
                    .into_iter()
                    .flat_map(QueueCommand::into_le_bytes)
                    .collect(),
            },
            Observation::encoded("intro.equipment-returned", &self.equipment)?,
        ]))
    }
}

#[derive(Clone, Copy)]
struct FlashbackCut {
    stage: IntroStage,
    count: u16,
}

fn flashback_outputs(
    prior: Option<FlashbackCut>,
    state: &IntroState,
    colours: &Palette,
    began: &FrameRecord,
) -> Result<Vec<Observation>, Outcome> {
    let Some(shown) = prior else {
        return Err(data_failure(None, "flashback preceding finished stage"));
    };
    let palette = if is_palette_published(shown, state.stage) {
        Some(colours)
    } else {
        None
    };
    let head = [
        CutEnd::Finished.observation()?,
        event_observation(&flashback_events(shown, state.stage))?,
        PalettePublication::of(palette).observation()?,
    ];
    let rows = published_rows(shown, state.stage, began)?;
    Ok(head
        .into_iter()
        .chain(rows.into_iter().map(|row| published_palette(colours, row)))
        .collect())
}

fn flashback_events(
    FlashbackCut {
        stage: before,
        count,
    }: FlashbackCut,
    stage: IntroStage,
) -> Vec<IntroEvent> {
    use IntroStage::{Fight, IntoFight, OutOfFight, PageOneWaits, PageTwoPending, Text};
    use PictureLayout::{PlainFight, PlainText, SplitBlend};
    match (before, stage, count) {
        (PageOneWaits, IntoFight, _) => Vec::from([
            IntroEvent::Flashback(FlashbackRequest::StartZebesFight),
            IntroEvent::Layout(SplitBlend),
        ]),
        (IntoFight, Fight, _) => Vec::from([
            IntroEvent::TextCleared,
            IntroEvent::Layout(PlainFight),
            IntroEvent::FlashingLightsBegin,
        ]),
        (Fight, PageTwoPending, _) => Vec::from([IntroEvent::TextUpdates(TextTiles::Paused)]),
        (PageTwoPending, OutOfFight, _) => Vec::from([
            IntroEvent::Layout(SplitBlend),
            IntroEvent::TextUpdates(TextTiles::Resumed),
        ]),
        (OutOfFight, OutOfFight, 1) => {
            Vec::from([IntroEvent::Flashback(FlashbackRequest::HideFightActors)])
        }
        (OutOfFight, Text, _) => Vec::from([IntroEvent::Layout(PlainText)]),
        _ => Vec::new(),
    }
}

const fn is_palette_published(
    FlashbackCut {
        stage: before,
        count,
    }: FlashbackCut,
    stage: IntroStage,
) -> bool {
    use IntroStage::{IntoFight, OutOfFight, PageOneWaits, PageTwoPending};
    matches!(
        (before, stage),
        (PageOneWaits, IntoFight) | (PageTwoPending, OutOfFight)
    ) || matches!(before, IntoFight | OutOfFight) && count % 4 == 0
}

fn published_rows(
    shown: FlashbackCut,
    stage: IntroStage,
    began: &FrameRecord,
) -> Result<Vec<PaletteRows>, Outcome> {
    Ok(if is_palette_published(shown, stage) {
        if shown.stage != IntroStage::IntoFight || word(&began.wram, BOSS_FLASH_TIMER)? == 0 {
            Vec::from([PaletteRows::Main, PaletteRows::SpriteSeven])
        } else {
            Vec::from([PaletteRows::Main])
        }
    } else {
        Vec::new()
    })
}

const fn is_waiting(stage: IntroStage) -> bool {
    matches!(
        stage,
        IntroStage::OpeningPause | IntroStage::FirstTune | IntroStage::SecondTune
    )
}

const fn is_slow_fading(stage: IntroStage) -> bool {
    matches!(
        stage,
        IntroStage::OpeningBrightens | IntroStage::OpeningDarkens | IntroStage::PageOneBrightens
    )
}

const fn should_compare_dissolve(part: Part, stage: IntroStage) -> bool {
    matches!(
        (stage, part),
        (
            IntroStage::ToScene
                | IntroStage::ToText
                | IntroStage::PageOneLoads
                | IntroStage::PageOneBrightens
                | IntroStage::PageOneWaits
                | IntroStage::IntoFight
                | IntroStage::Fight
                | IntroStage::PageTwoPending
                | IntroStage::OutOfFight
                | IntroStage::PageTwoWaits
                | IntroStage::IntoDiscovery
                | IntroStage::Discovery
                | IntroStage::PageThreePending
                | IntroStage::OutOfDiscovery
                | IntroStage::PageThreeWaits
                | IntroStage::IntoDelivery
                | IntroStage::Delivery
                | IntroStage::PageFourPending
                | IntroStage::OutOfDelivery
                | IntroStage::PageFourWaits,
            _,
        ) | (
            IntroStage::Text,
            Part::Opening | Part::Flashback | Part::Delivery
        )
    )
}

fn brightness(brightness: ScreenLight) -> Result<Vec<Observation>, Outcome> {
    #[derive(serde::Serialize)]
    enum Display {
        Lit,
        Blanked,
    }
    let display = match brightness {
        ScreenLight::Lit(_) => Display::Lit,
        ScreenLight::Blank(_) => Display::Blanked,
    };
    Ok(Vec::from([
        Observation::quantity(
            "intro.brightness.level",
            i64::from(brightness.level().get()),
        ),
        Observation::encoded("intro.brightness.blanked", &display)?,
    ]))
}

fn place<S: Copy + serde::Serialize>(
    name: &str,
    script: Option<ScriptPlace<S>>,
) -> Result<[Observation; 4], Outcome> {
    let field = |part: &str| format!("intro.{name}.{part}");
    let which = script.map(|place| place.script);
    let cursor = script.map(|place| place.cursor);
    let step = cursor.map(|current| match current.at {
        At::Before(StepIndex(0)) => At::Before(StepIndex(0)),
        At::Before(step) | At::On(step) => At::On(step),
    });
    let hold = cursor.map(|current| current.hold);
    let repeat = cursor.and_then(|current| current.counter);
    Ok([
        Observation::encoded(&field("script"), &which)?,
        Observation::encoded(&field("step"), &step)?,
        Observation::encoded(&field("hold"), &hold)?,
        Observation::encoded(&field("repeat"), &repeat)?,
    ])
}

fn scripts(state: &IntroState) -> Result<Vec<Observation>, Outcome> {
    Ok([
        place("baby", state.baby.map(|baby| baby.script))?,
        place("page", state.page)?,
        place("eyes", state.eyes)?,
        place("caret", state.caret.map(|caret| caret.script))?,
    ]
    .into_iter()
    .flatten()
    .collect())
}

fn glow_words(glow: Glow) -> [u16; 4] {
    [
        glow.at.column,
        glow.at.row,
        u16::from(glow.next.number()),
        glow.left,
    ]
}

fn glows_observed(glows: &Glows) -> Observation {
    let parts = glows
        .as_slice()
        .iter()
        .copied()
        .map(glow_words)
        .collect::<std::collections::BinaryHeap<[u16; 4]>>()
        .into_sorted_vec();
    Observation {
        field: "intro.glows".to_owned(),
        bytes: parts
            .iter()
            .flatten()
            .flat_map(|part| part.to_le_bytes())
            .collect(),
    }
}

const fn position(place: Option<Pair<Px>>) -> [Option<Px>; 2] {
    match place {
        Some(position) => [Some(position.x), Some(position.y)],
        None => [None, None],
    }
}

fn observations(view: &View) -> Result<Vec<Observation>, Outcome> {
    let state = &view.state;
    let scene = scene_observations(view)?;
    let places = place_observations(view)?;
    let turn = [
        glows_observed(&state.glows),
        Observation::encoded("intro.click-turn", &state.click)?,
    ];
    let brightness = brightness(state.brightness)?;
    let fade = if state.stage == IntroStage::FadingOut || is_slow_fading(state.stage) {
        Some(state.fade)
    } else {
        None
    };
    let fade_count = Observation::encoded("intro.fade-count", &fade)?;
    Ok(scene
        .into_iter()
        .chain(places)
        .chain(turn)
        .chain(brightness)
        .chain([fade_count])
        .collect())
}

fn scene_observations(view: &View) -> Result<Vec<Observation>, Outcome> {
    let state = &view.state;
    let wait = if is_waiting(state.stage) {
        Some(state.wait)
    } else {
        None
    };
    let dissolve = if should_compare_dissolve(view.part, state.stage) {
        Some(state.dissolve)
    } else {
        None
    };
    let progress = [
        Observation::encoded("intro.stage", &Some(state.stage))?,
        Observation::encoded("intro.wait", &wait)?,
        Observation::encoded("intro.dissolve", &dissolve)?,
    ];
    let figure = match view.part {
        Part::Flashback => Observation::encoded("intro.fight-visible", &state.fight)?,
        Part::Opening | Part::Delivery | Part::LastPages => {
            Observation::quantity("intro.height", i64::from(state.height))
        }
    };
    Ok(progress
        .into_iter()
        .chain(colour_observations(view))
        .chain([figure])
        .collect())
}

fn colour_observations(view: &View) -> impl Iterator<Item = Observation> {
    let state = &view.state;
    let FadingColours(fading_colours) = &state.colours;
    let Palette(shown_colours) = &view.colours;
    let fading = if view.part != Part::Opening
        && !(view.part == Part::Flashback && state.stage == IntroStage::PageOneWaits)
    {
        Some(Observation {
            field: "intro.colours".to_owned(),
            bytes: fading_colours
                .iter()
                .filter(|&(slot, _)| super::colours::is_slot_shown(usize::from(slot)))
                .flat_map(|(_, colour)| colour.levels().into_iter().chain(colour.steps()))
                .flat_map(u16::to_le_bytes)
                .collect(),
        })
    } else {
        None
    };
    let shown = if view.part == Part::LastPages {
        Some(Observation {
            field: "intro.colours-shown".to_owned(),
            bytes: shown_colours
                .iter()
                .enumerate()
                .filter(|&(slot, _)| super::colours::is_slot_shown(slot))
                .flat_map(|(_, colour)| colour.bits().to_le_bytes())
                .collect(),
        })
    } else {
        None
    };
    fading.into_iter().chain(shown)
}

fn place_observations(view: &View) -> Result<Vec<Observation>, Outcome> {
    let state = &view.state;
    let [baby_x, baby_y] = position(state.baby.map(|baby| baby.place));
    let baby = Observation::encoded("intro.baby.y", &baby_y)?;
    let delivered = if view.part == Part::Delivery {
        Vec::from([
            Observation::quantity("intro.pan", i64::from(u16::from(state.pan))),
            Observation::encoded("intro.baby.x", &baby_x)?,
        ])
    } else {
        Vec::new()
    };
    let scripts = scripts(state)?;
    let [caret_x, caret_y] = position(state.caret.map(|caret| caret.place));
    let caret = [
        Observation::encoded("intro.caret.x", &caret_x)?,
        Observation::encoded("intro.caret.y", &caret_y)?,
    ];
    Ok(std::iter::once(baby)
        .chain(delivered)
        .chain(scripts)
        .chain(caret)
        .collect())
}

#[cfg(test)]
mod tests;
