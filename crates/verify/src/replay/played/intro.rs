pub(crate) mod delivery;
pub(crate) mod indexed;

use super::platform::{Controller, finished, polled};
use super::{Report, Stop, rows::Rows, word};
use crate::replay::compare::Observation;
use crate::replay::music_request;
use crate::replay::readers::ExpectedCut;
use crate::replay::{data_failure, result::Outcome};
use crate::source::{self, WramByte, WramWord};
use core::num::Wrapping;
use game::production::played::intro::{self, FightInput, ScriptCut, ScriptTurn};
use game::production::{
    Production, Rules as ProductionRules, SceneContent, SceneFrame, SceneOutputs,
};
use game::{IntroState as GameIntro, ModeState};
use import::intro::{ListPlaces, Places};
use oracle_record::FrameRecord;
use render::light::{FadeCount, Level, ScreenLight};
use render::{Colour, Palette};
use scenes::intro::state::{
    Baby, BabyScript, Caret, CaretScript, ClickTurn, ColourSet, EyesScript, FadingColour,
    FadingColours, FightVisibility, Glow, Glows, IntroStage, IntroState, PageScript, Pan,
    ScriptPlace, Shows, StageWait, TextPlace,
};
use scenes::intro::{
    FightReply, FlashbackRequest, IntroContent, IntroEvent, IntroReport as Frame, Language,
    PictureLayout, RETURNED_EQUIPMENT, Rules, TextTiles,
};
use std::{ops::RangeInclusive, path::Path};
use types::program::{At, Cursor, Frames, Step, StepIndex, Times};
use types::{Pair, Px};

pub const OPENING_MASKED: &[&str] = &[
    "VRAM: the intro's tiles, the opening's words, page 1's letters and the eyes (E2)",
    "CGRAM: the opening's and page 1's colours, the intro's palettes as its setup loads them (content through T1's load)",
    "OAM: the caret (E1)",
    "the PPU mirrors the stages write: the layers and scrolls (E3, E4)",
    "what the intro's first frame sets outside it: her State and her drawing, the equipment lent and the button bindings, the area, the room's size, the door, layer 1's place, the line program and the colour effects (their owners', none in the loop before the battle on Zebes)",
];

pub const MASKED: &[&str] = &[
    "VRAM: the scene's tiles, page 5's, and the eyes' and the letters' tile words (E2)",
    "OAM: the baby and the caret (E1)",
    "the colour blend's bands while a dissolve runs, the HDMA object (E3)",
    "the PPU mirrors the stages write: the layers and colour math (E3)",
    "during flight: cycling colours, mode 7 art, sprite pictures, label tile attributes and the random draw during lag",
    "during arrival: the cartridge write and intermediate room setup before HUD publication",
];

const SEED_HELD: &[&str] = &[
    "from inside the last pages, the intro's State as the seed's work RAM holds it: the stage, the dissolve's count, the colours' levels and steps and the colours shown, the picture's height, the baby, the page, the eyes, the caret, the glows, the click turn and the brightness; as the intro begins, only that it begins",
    "the music request queue at the seed and the language from the options",
    "the pad as the game last latched it, which the movie's presses follow",
];

const LAST_PAGES_HELD: &[&str] = &[
    "the last pages' stage, scripts, colours, brightness, and options language",
    "the pad latch, music request queue, both frame counts and the random sequence",
    "Samus's health, the player's saved item bindings, shot charge, sound occupancy and room quake",
    super::start::ARRIVAL_SCREENS,
];

const BORROWED: &[&str] = &[
    "lag: whether each cut's frame of work finished",
    "lag: when a music set upload can return",
];

const FLASHBACK_BORROWED: &[&str] = &[
    "lag: whether each cut's frame of work finished",
    "Zebes encounter: the independently located expiry of its explosion hold",
];

pub(crate) const FLASHBACK_MASKED: &[&str] = &[
    "Zebes room play: demo, collision, movement, equipment, weapons and encounter",
    "the encounter's shake, palette effects, renderers' VRAM, OAM and CGRAM and layer mirrors",
];

fn fight_reply(began: &FrameRecord, current: &FrameRecord) -> Result<FightReply, Outcome> {
    const CALLBACK: WramWord = wram("ZEBES_BOSS_CALLBACK", 0x1b3d);
    const ELAPSED: WramWord = wram("ZEBES_BOSS_EXPLOSION_HOLD", 0x1b7d);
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
const STAGES: [(u16, IntroStage); 23] = [
    (BEGINS, IntroStage::Begins),
    (0xa5a7, IntroStage::OpeningLoads),
    (0xa5bd, IntroStage::OpeningBrightens),
    (0xa5f8, IntroStage::OpeningPause),
    (0xa613, IntroStage::FirstTune),
    (0xa639, IntroStage::SecondTuneLoads),
    (0xa64c, IntroStage::SecondTune),
    (0xa663, IntroStage::OpeningDarkens),
    (0xa66f, IntroStage::PageOneMadeReady),
    (0xa82b, IntroStage::PageOneLoads),
    (0xa84a, IntroStage::PageOneBrightens),
    (0xaeb8, IntroStage::PageOneWaits),
    (0xb250, IntroStage::IntoFight),
    (0xb35f, IntroStage::PageTwoPending),
    (0xb3f4, IntroStage::OutOfFight),
    (0xaf6c, IntroStage::PageTwoWaits),
    (TO_SCENE, IntroStage::ToScene),
    (0xb392, IntroStage::ToPageFive),
    (0xb458, IntroStage::ToText),
    (0xb1da, IntroStage::WaitingForPress),
    (0xa390, IntroStage::Text),
    (0xb72f, IntroStage::FadingOut),
    (0xbca0, IntroStage::Done),
];

pub(crate) fn active(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(word(wram, source::GAME_STATE)? == INTRO)
}

pub(crate) fn waiting_for_room(
    wram: &[u8],
    room: game::production::played::intro_rooms::Start,
) -> Result<bool, Outcome> {
    use game::production::played::intro_rooms::Start;
    let stage = match room {
        Start::Fight => IntroStage::PageOneWaits,
        Start::Discovery => IntroStage::PageTwoWaits,
    };
    Ok(active(wram)? && STAGES.contains(&(word(wram, source::CINEMATIC_ACTIVE)?, stage)))
}

const LANGUAGE: WramWord = wram("JAPANESE_TEXT", 0x09e2);
const TO_SCENE_COUNT: WramWord = wram("CINEMATIC_FUNCTION_TIMER", 0x1a49);
const TO_TEXT_COUNT: WramWord = wram("INTRO_CROSS_FADE_TIMER", 0x1a4b);
const LEVELS: [WramWord; 3] = [
    wram("INTRO_RED_LEVELS", 0x2400),
    wram("INTRO_GREEN_LEVELS", 0x2600),
    wram("INTRO_BLUE_LEVELS", 0x2800),
];
const STEPS: [WramWord; 3] = [
    wram("INTRO_RED_STEPS", 0x2a00),
    wram("INTRO_GREEN_STEPS", 0x2c00),
    wram("INTRO_BLUE_STEPS", 0x2e00),
];
const SHOWN_COLOURS: WramWord = wram("PALETTE_BUFFER", 0xc000);
const BOSS_FLASH_TIMER: WramWord = wram("ZEBES_BOSS_FLASH_TIMER", 0x1add);
const FIGHT_VISIBILITY: WramWord = wram("INTRO_FIGHT_VISIBILITY", 0x1a57);
const HEIGHT: WramWord = wram("CINEMATIC_BG1_Y", 0x1997);
const BABY_X: WramWord = wram("CINEMATIC_SPRITE_X", 0x1a99);
const BABY_Y: WramWord = wram("CINEMATIC_SPRITE_Y", 0x1ab9);
const BABY_LIST: WramWord = wram("CINEMATIC_SPRITE_LIST", 0x1b39);
const BABY_TIMER: WramWord = wram("CINEMATIC_SPRITE_TIMER", 0x1b79);
const BABY_COUNT: WramWord = wram("CINEMATIC_SPRITE_LOOP", 0x1b99);
const CARET_X: WramWord = wram("CINEMATIC_SPRITE_X", 0x1a9b);
const CARET_Y: WramWord = wram("CINEMATIC_SPRITE_Y", 0x1abb);
const CARET_LIST: WramWord = wram("CINEMATIC_SPRITE_LIST", 0x1b3b);
const CARET_TIMER: WramWord = wram("CINEMATIC_SPRITE_TIMER", 0x1b7b);
const PAGE_LIST: WramWord = wram("CINEMATIC_BG_LIST", 0x19d1);
const PAGE_TIMER: WramWord = wram("CINEMATIC_BG_TIMER", 0x19e1);
const EYES_LIST: WramWord = wram("CINEMATIC_BG_LIST", 0x19d3);
const EYES_TIMER: WramWord = wram("CINEMATIC_BG_TIMER", 0x19e3);
const GLOW_SLOTS: u16 = 8;
const GLOW_POINTER: WramWord = wram("INTRO_GLOW_POINTERS", 0x19f7);
const GLOW_TIMER: WramWord = wram("INTRO_GLOW_TIMERS", 0x1a07);
const GLOW_COLUMN: WramWord = wram("INTRO_GLOW_COLUMNS", 0x1a17);
const GLOW_ROW: WramWord = wram("INTRO_GLOW_ROWS", 0x1a27);
const GLOW_PALETTE: WramWord = wram("INTRO_GLOW_PALETTES", 0x1a37);
const GLOW_SET_SHIFT: u32 = 10;
const CLICK_TURN: WramWord = wram("INTRO_CLICK_TURN", 0x1ba1);
const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0f;
const FADE_COUNT: WramWord = wram("SCREEN_FADE_COUNTER", 0x0725);
const SLOW_FADE_COUNT: WramByte = WramByte {
    name: "SCREEN_FADE_DELAY",
    offset: 0x0723,
};
const CLICK_QUEUE: WramByte = WramByte {
    name: "SOUND_LIB3_QUEUE_NEXT",
    offset: 0x0648,
};
const QUEUE_ENTRIES: u8 = 0x0f;
const BINDINGS: WramWord = wram("BUTTON_BINDINGS", 0x09b2);
const SAVED_BINDINGS: WramWord = wram("SAVED_BUTTON_BINDINGS", 0x0d82);
const BINDING_COUNT: u16 = 7;

const fn wram(name: &'static str, offset: u16) -> WramWord {
    WramWord { name, offset }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Opening,
    Flashback,
    Delivery,
    LastPages,
}

pub(crate) fn starts(wram: &[u8]) -> Result<Option<Part>, Outcome> {
    if !active(wram)? {
        return Ok(None);
    }
    Ok(match word(wram, source::CINEMATIC_ACTIVE)? {
        BEGINS => Some(Part::Opening),
        TO_SCENE => Some(Part::LastPages),
        _ => None,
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
        let (assets, places) = crate::replay::cartridge::with_places(&image)?;
        Ok(Self::from_import(&assets, places.intro, part))
    }

    pub(crate) fn from_import(assets: &data::assets::Content, places: Places, part: Part) -> Self {
        let content = intro::content(&assets.scenes.intro);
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
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        if !finished(current) || state.intro.stage == IntroStage::Begins {
            return not_begun(current, state);
        }
        self.reading.part = delivery::next_part(self.reading.part, &current.wram)?;
        let recorded = self.reading.state(&current.wram)?;
        let expected = observations(&View {
            part: self.reading.part,
            state: &recorded,
            colours: &shown(&current.wram)?,
        });
        let actual = observations(&View {
            part: self.reading.part,
            state: &state.intro,
            colours: &state.colours,
        });
        Ok((expected, actual))
    }
}

fn not_begun(
    current: &FrameRecord,
    state: &intro::State,
) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
    let mut expected = brightness(brightness_of(&current.wram)?);
    let mut actual = brightness(state.intro.brightness);
    if finished(current) {
        let function = word(&current.wram, source::CINEMATIC_ACTIVE)?;
        let recorded = stage_observation(function);
        expected.push(Observation::quantity("intro.stage", recorded));
        actual.push(Observation::quantity(
            "intro.stage",
            stage_code(state.intro.stage),
        ));
    }
    Ok((expected, actual))
}

fn script_stage(function: u16) -> Option<IntroStage> {
    STAGES
        .iter()
        .find(|(at, _)| *at == function)
        .map(|&(_, stage)| stage)
}

fn stage_observation(function: u16) -> i64 {
    let Some(stage) = script_stage(function) else {
        return -1;
    };
    stage_code(stage)
}

pub(crate) struct Origin<'a> {
    pub(crate) row: &'a str,
    pub(crate) span: RangeInclusive<u64>,
    pub(crate) seed: FrameRecord,
}

pub(crate) fn play(
    rows: &mut Rows<'_>,
    rom: &Path,
    part: Part,
    Origin { row, span, seed }: Origin<'_>,
) -> Result<Report, Outcome> {
    let start = *span.start();
    let end = *span.end();
    let Scenes {
        content,
        mut reading,
    } = Scenes::import(rom, part)?;
    let report = |held, stop| Report {
        row: row.to_owned(),
        start,
        held,
        stop,
        seed_held: if part == Part::LastPages {
            LAST_PAGES_HELD
        } else {
            SEED_HELD
        },
        borrowed: match part {
            Part::Flashback => FLASHBACK_BORROWED,
            Part::LastPages => super::flight::BORROWED,
            Part::Opening | Part::Delivery => BORROWED,
        },
        masked: match part {
            Part::Opening => OPENING_MASKED,
            Part::Flashback | Part::Delivery => FLASHBACK_MASKED,
            Part::LastPages => MASKED,
        },
    };
    let admitted = word(&seed.wram, LANGUAGE).and_then(|language| {
        let language = match language {
            0 => Language::English,
            _ => Language::Japanese,
        };
        let japanese = |_| Outcome::Unsupported {
            cut: None,
            dependency: "the intro's Japanese pages".into(),
        };
        match part {
            Part::Opening => intro::begins(language).map_err(japanese),
            Part::Flashback | Part::Delivery | Part::LastPages => {
                let state = reading.state(&seed.wram)?;
                intro::admit(language, state, shown(&seed.wram)?).map_err(japanese)
            }
        }
    });
    let state = match admitted {
        Ok(state) => state,
        Err(outcome) => return Ok(report(0, Stop::At(super::at(start, outcome)))),
    };
    let controller = match Controller::seeded(&seed.wram) {
        Ok(controller) => controller,
        Err(outcome) => return Ok(report(0, Stop::At(super::at(start, outcome)))),
    };
    let script = playback(state, &seed)?;
    let run = match Run::admit(script, content, reading, start) {
        Ok(run) => run,
        Err(outcome) => return Ok(report(0, Stop::At(outcome))),
    };
    let (held, stop) = through(
        run,
        rows,
        rom,
        Playback {
            seed,
            cuts: start.saturating_add(1)..=end,
            controller,
        },
    )?;
    Ok(report(held, stop))
}

struct Playback {
    seed: FrameRecord,
    cuts: RangeInclusive<u64>,
    controller: Controller,
}

fn through(
    mut run: Run,
    rows: &mut Rows<'_>,
    rom: &Path,
    Playback {
        seed,
        cuts,
        mut controller,
    }: Playback,
) -> Result<(u64, Stop), Outcome> {
    let witnesses = rows.witnesses()?;
    let timing = witnesses.front_end()?;
    let part = run.reading.part;
    let mut held = 0;
    let mut last_pages = if part == Part::LastPages {
        Some((
            super::frame::seed(&seed.wram)?,
            super::start::arrival(&seed.wram)?,
            super::start::ArrivalInputs::last_pages(&seed.wram)?,
        ))
    } else {
        None
    };
    let mut previous = seed.clone();
    let mut began = seed;
    let end = *cuts.end();
    for cut in cuts {
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "played rows join"));
        }
        if last_pages.is_some() && super::flight::starts(&previous.wram)? {
            return Ok((
                held,
                Stop::At(Outcome::Difference {
                    cut,
                    field: "flight.active".into(),
                }),
            ));
        }
        let input = InputCut {
            controller,
            began: &began,
            previous: &previous,
            current: &current,
        };
        let (row, local) = rows.place(cut)?;
        if let Err(outcome) = run.step(input, cut, timing.load(&row, local)) {
            return Ok((held, Stop::At(super::at(cut, outcome))));
        }
        controller = controller.read(&current);
        let fields = last_pages
            .as_mut()
            .map(|(frame, ..)| advance_last_pages(frame, &current))
            .transpose()?;
        if let Some((expected, actual)) = fields
            && let Err(outcome) = crate::replay::compared(cut, &expected, &actual)
        {
            return Ok((held, Stop::At(outcome)));
        }
        if cut < end
            && let Some((frame, arrival, input)) = last_pages
            && let Some(journey) =
                game::production::played::flight::Journey::after_intro(&run.intro(cut)?.scene)
        {
            let checkpoint = Departure {
                intro: run.intro(cut)?.clone(),
                frame,
                controller,
                arrival,
                input,
            };
            let next = checkpoint.continue_flight(journey, cut)?;
            let (more, stop) =
                super::flight::through(next, rows, rom, (current, cut.saturating_add(1)..=end))?;
            return Ok((held.saturating_add(1).saturating_add(more), stop));
        }
        held = held.saturating_add(1);
        if finished(&current) {
            began = current.clone();
        }
        previous = current;
    }
    Ok((held, Stop::End))
}

fn advance_last_pages(
    frame: &mut game::production::played::frame::State,
    current: &FrameRecord,
) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
    let complete = finished(current);
    *frame = frame.after_intro_frame(complete.into());
    let mut expected = super::frame::expected(&current.wram)?.to_vec();
    let mut actual = super::frame::actual(*frame).to_vec();
    if complete {
        expected.push(super::frame::random_observation(super::frame::random(
            &current.wram,
        )?));
        actual.push(super::frame::random_observation(frame.random));
    }
    Ok((expected, actual))
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Departure {
    pub(crate) intro: intro::Playback,
    pub(crate) frame: game::production::played::frame::State,
    pub(crate) controller: Controller,
    pub(crate) arrival: game::production::flight_admission::ArrivalCarry,
    pub(crate) input: super::start::ArrivalInputs,
}

impl Departure {
    pub(crate) fn continue_flight(
        self,
        journey: game::production::played::flight::Journey,
        cut: u64,
    ) -> Result<super::flight::Continuation, Outcome> {
        let restored = super::flight::restored(&self, cut, "intro departure checkpoint")?;
        let journey = game::production::played::flight::Journey::after_intro(&restored.intro.scene)
            .filter(|after| *after == journey)
            .ok_or(Outcome::CheckpointFailure { cut })?;
        Ok(super::flight::Continuation {
            owners: game::production::flight_admission::Continuation {
                journey,
                arrival: restored.arrival,
                opening: restored.intro.opening,
            },
            frame: restored.frame,
            controller: restored.controller,
            input: restored.input,
        })
    }
}

fn playback(scene: intro::State, seed: &FrameRecord) -> Result<intro::Playback, Outcome> {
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
        state: intro::Playback,
        content: IntroContent,
        reading: Reading,
        cut: u64,
    ) -> Result<Self, Outcome> {
        let model = ModeState::Intro(GameIntro::Script(Box::new(state)));
        let scene = SceneContent::Intro(Box::new(content), music_request::bank()?);
        let rules = ProductionRules {
            intro: RULES,
            ..ProductionRules::default()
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

    fn intro(&self, cut: u64) -> Result<&intro::Playback, Outcome> {
        let Some(ModeState::Intro(GameIntro::Script(state))) = &self.selected.world().mode else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        Ok(state)
    }

    fn step(
        &mut self,
        input: InputCut<'_>,
        cut: u64,
        load: flow::modes::MusicLoadTiming,
    ) -> Result<(), Outcome> {
        let part = self.reading.part;
        let turn = frame_input(part, input)?;
        let selected = SceneFrame::Intro(ScriptCut { turn, load }).into();
        let fail = || Outcome::CheckpointFailure { cut };
        let checkpoint = self.selected.save().map_err(|_| fail())?;
        let mut restored = self
            .independently_admitted
            .restore_from(&checkpoint)
            .map_err(|_| fail())?;
        let report = self
            .selected
            .advance(selected)
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played frame {}", crate::replay::failure_text(&fault)),
            })?;
        let replayed = restored.advance(selected).map_err(|_| fail())?;
        if replayed != report || restored != self.selected {
            return Err(fail());
        }
        let Some(SceneOutputs::Intro(report)) = report.scene else {
            return Err(fail());
        };
        let Some(SceneContent::Intro(content, _)) = &self.selected.content().scene else {
            return Err(fail());
        };
        let expected = self.reading.expected(input.began, input.current, content)?;
        let playback = self.intro(cut)?;
        let music = playback.opening.music();
        music_request::compare(input.current, cut, music, &music.reply())?;
        let (mut actual, outputs) = actual(part, &playback.scene, report.as_deref())?;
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
    if polled(previous) && word(&previous.wram, source::JOYPAD1_LASTKEYS)? != controller.held {
        return Err(data_failure(None, "played pad alignment"));
    }
    let fight = match (part, finished(current)) {
        (Part::Flashback, true) => FightInput::Scoped(fight_reply(began, current)?),
        (Part::Delivery, true) => FightInput::ScopedScene(delivery::reply(began, current)?),
        _ => FightInput::Integrated,
    };
    Ok(ScriptTurn::Frame(
        super::screens::frame_end(current, controller),
        fight,
    ))
}

fn actual(
    part: Part,
    state: &intro::State,
    report: Option<&Frame>,
) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
    let Some(report) = report else {
        let semantics = brightness(state.intro.brightness);
        let outputs = if part == Part::Flashback {
            Vec::from([Observation::quantity("intro.frame-finished", 0)])
        } else {
            Vec::new()
        };
        return Ok((semantics, outputs));
    };
    let semantics = observations(&View {
        part,
        state: &state.intro,
        colours: &state.colours,
    });
    let outputs = Reported {
        caret: CaretVisibility::from(report.caret.is_some()),
        clicks: count(
            report,
            IntroEvent::Effect(sound::EffectOffer::usual(sound::CueId::IntroClick)),
        ),
        music: report
            .music
            .iter()
            .map(crate::replay::music_request::words)
            .map(|offer| offer.map(|pair| pair[0]))
            .collect::<Result<_, _>>()?,
        equipment: ReturnedEquipment::from(
            count(report, IntroEvent::EquipmentSet(RETURNED_EQUIPMENT)) > 0,
        ),
    };
    let mut outputs = outputs.observations();
    if part == Part::Flashback {
        outputs.extend([
            Observation::quantity("intro.frame-finished", 1),
            event_observation(&report.events),
            Observation::quantity(
                "intro.palette-published",
                i64::from(report.colours.is_some()),
            ),
        ]);
        if let Some(palette) = &report.colours {
            outputs.extend([
                published_palette(palette, PaletteRows::Main),
                published_palette(palette, PaletteRows::SpriteSeven),
            ]);
        }
    }
    Ok((semantics, outputs))
}

fn event_observation(events: &[IntroEvent]) -> Observation {
    use FlashbackRequest::{HideFightSamusAndShots, StartZebesFight};
    use PictureLayout::{PlainFight, PlainText, SplitBlend};
    Observation {
        field: "intro.events".into(),
        bytes: events
            .iter()
            .filter_map(|event| {
                Some(match event {
                    IntroEvent::Flashback(StartZebesFight) => 1,
                    IntroEvent::Layout(SplitBlend) => 2,
                    IntroEvent::TextCleared => 3,
                    IntroEvent::Layout(PlainFight) => 4,
                    IntroEvent::FlashingLightsBegin => 5,
                    IntroEvent::TextUpdates(TextTiles::Paused) => 6,
                    IntroEvent::TextUpdates(TextTiles::Resumed) => 7,
                    IntroEvent::Flashback(HideFightSamusAndShots) => 8,
                    IntroEvent::Layout(PlainText) => 9,
                    IntroEvent::Discovery(scenes::intro::DiscoveryRequest::StartDiscovery) => 10,
                    IntroEvent::Discovery(scenes::intro::DiscoveryRequest::FinishDiscovery) => 11,
                    IntroEvent::PictureSelected(scenes::intro::ScenePicture::Discovery) => 12,
                    IntroEvent::PictureSelected(scenes::intro::ScenePicture::Delivery) => 13,
                    IntroEvent::PictureSelected(scenes::intro::ScenePicture::Examination) => 14,
                    IntroEvent::Layout(PictureLayout::PlainScene) => 15,
                    IntroEvent::Effect(_) | IntroEvent::EquipmentSet(_) => return None,
                })
            })
            .collect(),
    }
}

#[derive(Clone, Copy)]
enum PaletteRows {
    Main,
    SpriteSeven,
}

fn published_palette(palette: &Palette, rows: PaletteRows) -> Observation {
    let (field, range) = match rows {
        PaletteRows::Main => ("intro.palette", 0..240),
        PaletteRows::SpriteSeven => ("intro.palette-sprite7", 240..256),
    };
    let colours = match palette.0.get(range) {
        Some(colours) => colours,
        None => &[],
    };
    Observation {
        field: field.into(),
        bytes: colours
            .iter()
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect(),
    }
}

pub(crate) fn flashback_composite_row(
    current: &FrameRecord,
    colours: &Palette,
) -> Result<Option<(Observation, Observation)>, Outcome> {
    if !matches!(current.video_frame, 2331 | 2335) || !finished(current) {
        return Ok(None);
    }
    let field = "intro.flashback-composite-sprite7";
    let expected = Observation {
        field: field.into(),
        bytes: (240..256)
            .map(|index| table(&current.wram, SHOWN_COLOURS, index))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect(),
    };
    let mut actual = published_palette(colours, PaletteRows::SpriteSeven);
    actual.field = field.into();
    Ok(Some((expected, actual)))
}

fn count(report: &Frame, event: IntroEvent) -> i64 {
    i64::try_from(report.events.iter().filter(|&&of| of == event).count()).unwrap_or(i64::MAX)
}

fn lag_observations(part: Part) -> Vec<Observation> {
    if part == Part::Flashback {
        Vec::from([Observation::quantity("intro.frame-finished", 0)])
    } else {
        Vec::new()
    }
}

fn repeat_times(content: &IntroContent) -> Option<u16> {
    content.baby[BabyScript::Examination]
        .0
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

fn caret_shown(state: &IntroState, content: &IntroContent) -> bool {
    let Some(caret) = state.caret else {
        return false;
    };
    matches!(
        content.caret[caret.script.script].showing(caret.script.cursor),
        Some(Shows::Image(_))
    )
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
    previous_flashback: Option<(IntroStage, u16)>,
}

impl Reading {
    fn page_seed(
        &mut self,
        record: &FrameRecord,
        page: IntroStage,
    ) -> Result<intro::State, Outcome> {
        if !finished(record) || !active(&record.wram)? || word(&record.wram, LANGUAGE)? != 0 {
            return Err(data_failure(None, "finished English intro seed"));
        }
        let state = self.state(&record.wram)?;
        if state.stage != page {
            return Err(data_failure(
                None,
                "intro seed at the required waiting page",
            ));
        }
        intro::admit(Language::English, state, shown(&record.wram)?)
            .map_err(|_| data_failure(None, "indexed intro admission"))
    }

    fn expected(
        &mut self,
        began: &FrameRecord,
        current: &FrameRecord,
        content: &IntroContent,
    ) -> Result<ExpectedCut, Outcome> {
        let (semantics, outputs) = if finished(current) {
            self.expected_finished(began, current, content)?
        } else {
            let semantics = brightness(brightness_of(&current.wram)?);
            let outputs = lag_observations(self.part);
            (semantics, outputs)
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
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let prior = self.previous_flashback;
        let state = self.state(&current.wram)?;
        let colours = shown(&current.wram)?;
        let semantics = observations(&View {
            part: self.part,
            state: &state,
            colours: &colours,
        });
        let mut outputs = Reported {
            caret: CaretVisibility::from(caret_shown(&state, content)),
            clicks: i64::from(clicks(began, current)?),
            music: music_requests(began, current)?,
            equipment: ReturnedEquipment::from(returned(began, current)?),
        }
        .observations();
        if self.part == Part::Flashback {
            outputs.extend(flashback_outputs(prior, &state, &colours, began)?);
        }
        Ok((semantics, outputs))
    }

    fn state(&mut self, wram: &[u8]) -> Result<IntroState, Outcome> {
        let stage = if self.part == Part::Delivery {
            delivery::stage(wram)?
        } else {
            self.stage(wram)?
        };
        self.state_at(wram, stage)
    }

    fn stage(&self, wram: &[u8]) -> Result<IntroStage, Outcome> {
        let function = word(wram, source::CINEMATIC_ACTIVE)?;
        match function {
            SHOWN if self.part == Part::Flashback && self.fight == Flashback::BeforeReturn => {
                Ok(IntroStage::Fight)
            }
            SHOWN if self.part != Part::LastPages || self.page_five == PageFive::Begun => {
                Ok(IntroStage::Text)
            }
            SHOWN => Ok(IntroStage::Scene),
            function => {
                script_stage(function).ok_or_else(|| data_failure(None, "played intro stage"))
            }
        }
    }

    fn state_at(&mut self, wram: &[u8], stage: IntroStage) -> Result<IntroState, Outcome> {
        if matches!(stage, IntroStage::ToPageFive | IntroStage::ToText) {
            self.page_five = PageFive::Begun;
        }
        if matches!(
            stage,
            IntroStage::PageTwoPending | IntroStage::OutOfFight | IntroStage::PageTwoWaits
        ) {
            self.fight = Flashback::Returned;
        }
        let dissolve = word(
            wram,
            if (self.part == Part::Delivery && delivery::return_count(stage))
                || matches!(
                    stage,
                    IntroStage::ToText | IntroStage::OutOfFight | IntroStage::PageTwoWaits
                )
                || stage == IntroStage::Text && self.fight == Flashback::Returned
            {
                TO_TEXT_COUNT
            } else {
                TO_SCENE_COUNT
            },
        )?;
        if matches!(self.part, Part::Flashback | Part::Delivery) {
            self.previous_flashback = Some((stage, dissolve));
        }
        let wait = if holding(stage) {
            StageWait::new(dissolve).ok_or_else(|| data_failure(None, "played intro wait"))?
        } else {
            StageWait::ZERO
        };
        let fade = if slow_fading(stage) {
            u16::from(
                SLOW_FADE_COUNT
                    .read(wram)
                    .map_err(|_| data_failure(None, SLOW_FADE_COUNT.name))?,
            )
        } else {
            word(wram, FADE_COUNT)?
        };
        Ok(IntroState {
            stage,
            wait,
            colours: colours(wram)?,
            dissolve,
            pan: if self.part == Part::Delivery {
                delivery::pan(wram)?
            } else {
                Pan::AT_REST
            },
            height: if self.part == Part::Flashback {
                0
            } else {
                word(wram, HEIGHT)?.cast_signed()
            },
            fight: if self.part == Part::Flashback && word(wram, FIGHT_VISIBILITY)? != 0 {
                FightVisibility::InFront
            } else {
                FightVisibility::Hidden
            },
            baby: match self.part {
                Part::Flashback => None,
                Part::Delivery => delivery::baby(self, wram, stage)?,
                Part::Opening | Part::LastPages => self.baby(wram)?,
            },
            page: script(
                wram,
                [PAGE_LIST, PAGE_TIMER],
                &self.places.pages,
                [
                    PageScript::One,
                    PageScript::Two,
                    PageScript::Three,
                    PageScript::Four,
                    PageScript::Five,
                    PageScript::Six,
                ],
            )?,
            eyes: script(
                wram,
                [EYES_LIST, EYES_TIMER],
                &self.places.eyes,
                [EyesScript::Blinking, EyesScript::Staring],
            )?,
            caret: self.caret(wram)?,
            glows: glows(wram)?,
            click: if word(wram, CLICK_TURN)? == 0 {
                ClickTurn::Off
            } else {
                ClickTurn::On
            },
            brightness: brightness_of(wram)?,
            fade: FadeCount::new(fade).ok_or_else(|| data_failure(None, "played intro fade"))?,
        })
    }

    fn baby(&self, wram: &[u8]) -> Result<Option<Baby>, Outcome> {
        let list = word(wram, BABY_LIST)?;
        if list == 0 {
            return Ok(None);
        }
        let count = word(wram, BABY_COUNT)?;
        Ok(Some(Baby {
            place: Pair {
                x: Wrapping(word(wram, BABY_X)?),
                y: Wrapping(word(wram, BABY_Y)?),
            },
            script: ScriptPlace {
                script: BabyScript::Examination,
                cursor: Cursor {
                    at: step_at(&self.places.baby, list)?,
                    hold: hold(wram, BABY_TIMER)?,
                    counter: Times::new(count).filter(|_| Some(count) != self.repeat_times),
                },
            },
        }))
    }

    fn caret(&self, wram: &[u8]) -> Result<Option<Caret>, Outcome> {
        let Some(script) = script(
            wram,
            [CARET_LIST, CARET_TIMER],
            &self.places.caret,
            [CaretScript::Steady, CaretScript::Blinking],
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

fn step_at(places: &ListPlaces, pointer: u16) -> Result<At, Outcome> {
    places
        .step_at(pointer)
        .ok_or_else(|| data_failure(None, "played intro list"))
}

fn hold(wram: &[u8], timer: WramWord) -> Result<Frames, Outcome> {
    Frames::new(word(wram, timer)?).ok_or_else(|| data_failure(None, "played intro hold"))
}

fn script<S: Copy, const N: usize>(
    wram: &[u8],
    [list, timer]: [WramWord; 2],
    places: &[ListPlaces; N],
    scripts: [S; N],
) -> Result<Option<ScriptPlace<S>>, Outcome> {
    let pointer = word(wram, list)?;
    if pointer == 0 {
        return Ok(None);
    }
    let (script, step) = places
        .iter()
        .zip(scripts)
        .find_map(|(places, script)| places.step_at(pointer).map(|step| (script, step)))
        .ok_or_else(|| data_failure(None, "played intro list"))?;
    Ok(Some(ScriptPlace {
        script,
        cursor: Cursor {
            at: step,
            hold: hold(wram, timer)?,
            counter: None,
        },
    }))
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
    let mut colours = FadingColours::still_black();
    for (colour, index) in colours.0.iter_mut().zip(0_u16..) {
        let mut fading = FadingColour::STILL_BLACK;
        for ((level, step), (levels, steps)) in fading
            .levels
            .iter_mut()
            .zip(&mut fading.steps)
            .zip(LEVELS.iter().zip(STEPS))
        {
            *level = table(wram, *levels, index)?;
            *step = table(wram, steps, index)?;
        }
        *colour = fading;
    }
    Ok(colours)
}

fn shown(wram: &[u8]) -> Result<Palette, Outcome> {
    let mut palette = Palette([Colour::BLACK; render::PALETTE_SLOTS]);
    for (colour, index) in palette.0.iter_mut().zip(0_u16..) {
        *colour = Colour::new(table(wram, SHOWN_COLOURS, index)?)
            .ok_or_else(|| data_failure(None, "played intro colours"))?;
    }
    Ok(palette)
}

fn glows(wram: &[u8]) -> Result<Glows, Outcome> {
    let mut glows = Vec::new();
    for slot in 0..GLOW_SLOTS {
        let of = |at: WramWord| table(wram, at, slot);
        if of(GLOW_POINTER)? == 0 {
            continue;
        }
        let set = u8::try_from(of(GLOW_PALETTE)? >> GLOW_SET_SHIFT)
            .ok()
            .and_then(ColourSet::new)
            .ok_or_else(|| data_failure(None, "played intro glow"))?;
        glows.push(Glow {
            at: TextPlace {
                column: of(GLOW_COLUMN)?,
                row: of(GLOW_ROW)?,
            },
            next: set,
            left: of(GLOW_TIMER)?,
        });
    }
    Glows::new(glows).ok_or_else(|| data_failure(None, "played intro glow"))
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

fn music_requests(began: &FrameRecord, current: &FrameRecord) -> Result<Vec<u16>, Outcome> {
    Ok(
        crate::replay::music_request::queued_since(&began.wram, &current.wram)?
            .into_iter()
            .map(|[entry, _]| entry)
            .collect(),
    )
}

fn returned(began: &FrameRecord, current: &FrameRecord) -> Result<bool, Outcome> {
    let missiles = |record: &FrameRecord| -> Result<[u16; 2], Outcome> {
        Ok([
            word(&record.wram, source::SAMUS_MISSILES)?,
            word(&record.wram, source::SAMUS_MAX_MISSILES)?,
        ])
    };
    let mut restored = true;
    for binding in 0..BINDING_COUNT {
        restored &= table(&current.wram, BINDINGS, binding)?
            == table(&current.wram, SAVED_BINDINGS, binding)?;
    }
    Ok(missiles(began)? != [0, 0] && missiles(current)? == [0, 0] && restored)
}

struct View<'a> {
    part: Part,
    state: &'a IntroState,
    colours: &'a Palette,
}

enum CaretVisibility {
    Shown,
    Hidden,
}

impl From<bool> for CaretVisibility {
    fn from(shown: bool) -> Self {
        if shown { Self::Shown } else { Self::Hidden }
    }
}

enum ReturnedEquipment {
    Returned,
    Unchanged,
}

impl From<bool> for ReturnedEquipment {
    fn from(returned: bool) -> Self {
        if returned {
            Self::Returned
        } else {
            Self::Unchanged
        }
    }
}

struct Reported {
    caret: CaretVisibility,
    clicks: i64,
    music: Vec<u16>,
    equipment: ReturnedEquipment,
}

impl Reported {
    fn observations(self) -> Vec<Observation> {
        Vec::from([
            Observation::quantity(
                "intro.caret.shown",
                i64::from(matches!(self.caret, CaretVisibility::Shown)),
            ),
            Observation::quantity("intro.clicks", self.clicks),
            Observation {
                field: "intro.music-requests".into(),
                bytes: self.music.into_iter().flat_map(u16::to_le_bytes).collect(),
            },
            Observation::quantity(
                "intro.equipment-returned",
                i64::from(matches!(self.equipment, ReturnedEquipment::Returned)),
            ),
        ])
    }
}

fn flashback_outputs(
    prior: Option<(IntroStage, u16)>,
    state: &IntroState,
    colours: &Palette,
    began: &FrameRecord,
) -> Result<Vec<Observation>, Outcome> {
    use IntroStage::{Fight, IntoFight, OutOfFight, PageOneWaits, PageTwoPending, Text};
    use PictureLayout::{PlainFight, PlainText, SplitBlend};
    let Some((before, count)) = prior else {
        return Err(data_failure(None, "flashback preceding finished stage"));
    };
    let events: &[IntroEvent] = match (before, state.stage) {
        (PageOneWaits, IntoFight) => &[
            IntroEvent::Flashback(FlashbackRequest::StartZebesFight),
            IntroEvent::Layout(SplitBlend),
        ],
        (IntoFight, Fight) => &[
            IntroEvent::TextCleared,
            IntroEvent::Layout(PlainFight),
            IntroEvent::FlashingLightsBegin,
        ],
        (Fight, PageTwoPending) => &[IntroEvent::TextUpdates(TextTiles::Paused)],
        (PageTwoPending, OutOfFight) => &[
            IntroEvent::Layout(SplitBlend),
            IntroEvent::TextUpdates(TextTiles::Resumed),
        ],
        (OutOfFight, OutOfFight) if count == 1 => &[IntroEvent::Flashback(
            FlashbackRequest::HideFightSamusAndShots,
        )],
        (OutOfFight, Text) => &[IntroEvent::Layout(PlainText)],
        _ => &[],
    };
    let publishes = matches!(
        (before, state.stage),
        (PageOneWaits, IntoFight) | (PageTwoPending, OutOfFight)
    ) || matches!(before, IntoFight | OutOfFight) && count % 4 == 0;
    let mut outputs = Vec::from([
        Observation::quantity("intro.frame-finished", 1),
        event_observation(events),
        Observation::quantity("intro.palette-published", i64::from(publishes)),
    ]);
    if publishes {
        outputs.push(published_palette(colours, PaletteRows::Main));
        if before != IntoFight || word(&began.wram, BOSS_FLASH_TIMER)? == 0 {
            outputs.push(published_palette(colours, PaletteRows::SpriteSeven));
        }
    }
    Ok(outputs)
}

const fn holding(stage: IntroStage) -> bool {
    matches!(
        stage,
        IntroStage::OpeningPause | IntroStage::FirstTune | IntroStage::SecondTune
    )
}

const fn slow_fading(stage: IntroStage) -> bool {
    matches!(
        stage,
        IntroStage::OpeningBrightens | IntroStage::OpeningDarkens | IntroStage::PageOneBrightens
    )
}

const fn dissolve_compared(part: Part, stage: IntroStage) -> bool {
    match stage {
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
        | IntroStage::PageFourWaits => true,
        IntroStage::Text => !matches!(part, Part::LastPages),
        IntroStage::Begins
        | IntroStage::OpeningLoads
        | IntroStage::OpeningBrightens
        | IntroStage::OpeningPause
        | IntroStage::FirstTune
        | IntroStage::SecondTuneLoads
        | IntroStage::SecondTune
        | IntroStage::OpeningDarkens
        | IntroStage::PageOneMadeReady
        | IntroStage::Scene
        | IntroStage::ToPageFive
        | IntroStage::WaitingForPress
        | IntroStage::FadingOut
        | IntroStage::Done => false,
    }
}

fn brightness(brightness: ScreenLight) -> Vec<Observation> {
    Vec::from([
        Observation::quantity(
            "intro.brightness.level",
            i64::from(brightness.level().get()),
        ),
        Observation::quantity(
            "intro.brightness.blanked",
            i64::from(matches!(brightness, ScreenLight::Blank(_))),
        ),
    ])
}

fn place(name: &str, script: Option<(i64, Cursor)>) -> [Observation; 4] {
    let field =
        |part: &str, value: i64| Observation::quantity(format!("intro.{name}.{part}"), value);
    let Some((which, progress)) = script else {
        return [
            field("script", -1),
            field("step", -1),
            field("hold", -1),
            field("repeat", -1),
        ];
    };
    let step = match progress.at {
        At::Before(StepIndex(0)) => -2,
        At::Before(StepIndex(at)) | At::On(StepIndex(at)) => i64::try_from(at).unwrap_or(i64::MAX),
    };
    let repeat = repeat_observation(progress.counter);
    [
        field("script", which),
        field("step", step),
        field("hold", i64::from(progress.hold.get())),
        field("repeat", repeat),
    ]
}

fn repeat_observation(count: Option<Times>) -> i64 {
    let Some(count) = count else {
        return -1;
    };
    i64::from(count.get())
}

const fn stage_code(stage: IntroStage) -> i64 {
    match stage {
        IntroStage::Begins => 10,
        IntroStage::OpeningLoads => 11,
        IntroStage::OpeningBrightens => 12,
        IntroStage::OpeningPause => 13,
        IntroStage::FirstTune => 14,
        IntroStage::SecondTuneLoads => 15,
        IntroStage::SecondTune => 16,
        IntroStage::OpeningDarkens => 17,
        IntroStage::PageOneMadeReady => 18,
        IntroStage::PageOneLoads => 19,
        IntroStage::PageOneBrightens => 20,
        IntroStage::PageOneWaits => 21,
        IntroStage::ToScene => 0,
        IntroStage::Scene => 1,
        IntroStage::ToPageFive => 2,
        IntroStage::ToText => 3,
        IntroStage::Text => 4,
        IntroStage::WaitingForPress => 5,
        IntroStage::FadingOut => 6,
        IntroStage::Done => 7,
        IntroStage::IntoFight => 22,
        IntroStage::Fight => 23,
        IntroStage::PageTwoPending => 24,
        IntroStage::OutOfFight => 25,
        IntroStage::PageTwoWaits => 26,
        IntroStage::IntoDiscovery => 27,
        IntroStage::Discovery => 28,
        IntroStage::PageThreePending => 29,
        IntroStage::OutOfDiscovery => 30,
        IntroStage::PageThreeWaits => 31,
        IntroStage::IntoDelivery => 32,
        IntroStage::Delivery => 33,
        IntroStage::PageFourPending => 34,
        IntroStage::OutOfDelivery => 35,
        IntroStage::PageFourWaits => 36,
    }
}

fn scripts(state: &IntroState) -> Vec<Observation> {
    let mut fields = Vec::new();
    fields.extend(place(
        "baby",
        state.baby.map(|baby| {
            (
                i64::from(baby.script.script == BabyScript::Delivery),
                baby.script.cursor,
            )
        }),
    ));
    fields.extend(place(
        "page",
        state.page.map(|page| {
            let which = match page.script {
                PageScript::One => 1,
                PageScript::Two => 2,
                PageScript::Three => 3,
                PageScript::Four => 4,
                PageScript::Five => 5,
                PageScript::Six => 6,
            };
            (which, page.cursor)
        }),
    ));
    fields.extend(place(
        "eyes",
        state.eyes.map(|eyes| {
            let which = match eyes.script {
                EyesScript::Blinking => 0,
                EyesScript::Staring => 1,
            };
            (which, eyes.cursor)
        }),
    ));
    fields.extend(place(
        "caret",
        state.caret.map(|caret| {
            let which = match caret.script.script {
                CaretScript::Steady => 0,
                CaretScript::Blinking => 1,
            };
            (which, caret.script.cursor)
        }),
    ));
    fields
}

fn glows_observed(glows: &Glows) -> Observation {
    let mut parts: Vec<[u16; 4]> = glows
        .as_slice()
        .iter()
        .map(|glow| {
            [
                glow.at.column,
                glow.at.row,
                u16::from(glow.next.number()),
                glow.left,
            ]
        })
        .collect();
    parts.sort_unstable();
    Observation {
        field: "intro.glows".to_owned(),
        bytes: parts
            .iter()
            .flatten()
            .flat_map(|part| part.to_le_bytes())
            .collect(),
    }
}

fn position(place: Option<Pair<Px>>) -> [i64; 2] {
    let Some(place) = place else {
        return [-1; 2];
    };
    [i64::from(place.x.0), i64::from(place.y.0)]
}

fn observations(view: &View<'_>) -> Vec<Observation> {
    let state = view.state;
    let quantity = Observation::quantity;
    let mut fields = Vec::from([
        quantity("intro.stage", stage_code(state.stage)),
        quantity(
            "intro.wait",
            if holding(state.stage) {
                i64::from(state.wait.frames())
            } else {
                -1
            },
        ),
        quantity(
            "intro.dissolve",
            if dissolve_compared(view.part, state.stage) {
                i64::from(state.dissolve)
            } else {
                -1
            },
        ),
    ]);
    if view.part != Part::Opening
        && !(view.part == Part::Flashback && state.stage == IntroStage::PageOneWaits)
    {
        fields.push(Observation {
            field: "intro.colours".to_owned(),
            bytes: state
                .colours
                .0
                .iter()
                .flat_map(|colour| colour.levels.into_iter().chain(colour.steps))
                .flat_map(u16::to_le_bytes)
                .collect(),
        });
    }
    if view.part == Part::LastPages {
        fields.push(Observation {
            field: "intro.colours-shown".to_owned(),
            bytes: view
                .colours
                .0
                .iter()
                .flat_map(|colour| colour.bits().to_le_bytes())
                .collect(),
        });
    }
    fields.push(match view.part {
        Part::Flashback => quantity(
            "intro.fight-visible",
            i64::from(state.fight == FightVisibility::InFront),
        ),
        Part::Opening | Part::Delivery | Part::LastPages => {
            quantity("intro.height", i64::from(state.height))
        }
    });
    let [baby_x, baby_y] = position(state.baby.map(|baby| baby.place));
    fields.push(quantity("intro.baby.y", baby_y));
    if view.part == Part::Delivery {
        fields.extend([
            quantity("intro.pan", i64::from(u16::from(state.pan))),
            quantity("intro.baby.x", baby_x),
        ]);
    }
    fields.extend(scripts(state));
    let [caret_x, caret_y] = position(state.caret.map(|caret| caret.place));
    fields.extend([
        quantity("intro.caret.x", caret_x),
        quantity("intro.caret.y", caret_y),
    ]);
    fields.push(glows_observed(&state.glows));
    fields.push(quantity(
        "intro.click-turn",
        i64::from(state.click == ClickTurn::On),
    ));
    fields.extend(brightness(state.brightness));
    fields.push(quantity(
        "intro.fade-count",
        if state.stage == IntroStage::FadingOut || slow_fading(state.stage) {
            i64::from(state.fade.get())
        } else {
            -1
        },
    ));
    fields
}

#[cfg(test)]
mod tests;
