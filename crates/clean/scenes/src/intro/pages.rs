use core::num::Wrapping;

use crate::intro::state::{
    Caret, CaretScript, ClickTurn, ColourSet, EyesScript, Glow, IntroStage, IntroState, PageScript,
    ScriptPlace, TextPlace,
};
use sound::{CueId, EffectOffer, MusicRequest};
use types::{Pair, Px};

use crate::fade_rhythm::Rules;
use crate::intro::content::IntroContent;
use crate::intro::dissolve::dissolve_begins;
use crate::intro::report::{IntroEvent, IntroReport, Recoloured};
use crate::intro::scene::return_cued;
use crate::intro::script::{Letter, Shows, Signal, Step};

const CELL: u16 = 8;
const GLOW_HOLD: u16 = 5;
const SPACE: char = ' ';

pub(crate) fn page_five_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    state.stage = IntroStage::ToText;
    state.begin_page(PageScript::Five, content);
    dissolve_begins(state, content, &content.text, report);
}

pub(crate) fn press_turns_the_page(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    state.stage = IntroStage::Text;
    report.events.push(IntroEvent::TextCleared);
    state.begin_page(PageScript::Six, content);
    state.eyes = Some(ScriptPlace::start(EyesScript::Staring));
    report.music.push(MusicRequest::stop());
}

pub(crate) fn take_signal(
    state: &mut IntroState,
    signal: Signal,
    rules: Rules,
    report: &mut IntroReport,
) {
    match signal {
        Signal::PageFive => {
            if matches!(state.stage, IntroStage::Scene) {
                state.stage = IntroStage::ToPageFive;
            }
        }
        Signal::PageFour => return_cued(
            state,
            IntroStage::Delivery,
            IntroStage::PageFourPending,
            report,
        ),
        Signal::WaitForPress => state.page_waits(IntroStage::WaitingForPress),
        Signal::WaitForPressThenFight => state.page_waits(IntroStage::PageOneWaits),
        Signal::WaitForDiscovery => state.page_waits(IntroStage::PageTwoWaits),
        Signal::WaitForDelivery => state.page_waits(IntroStage::PageThreeWaits),
        Signal::WaitForExamination => state.page_waits(IntroStage::PageFourWaits),
        Signal::CaretBlinks => state.caret_blinks(),
        Signal::Finish => {
            state.stage = IntroStage::FadingOut;
            state.fade = rules.rhythm;
        }
    }
}

pub(crate) fn letter_is_typed(
    state: &mut IntroState,
    letter: Letter,
    next: Option<&Step>,
    report: &mut IntroReport,
) {
    state.click = state.click.turned();
    if state.click == ClickTurn::On && letter.glyph != SPACE {
        report
            .events
            .push(IntroEvent::Effect(EffectOffer::usual(CueId::IntroClick)));
    }
    state.glows.place(Glow {
        at: letter.at,
        next: ColourSet::FIRST,
        left: 1,
    });
    if let Some(caret) = &mut state.caret {
        caret.place = caret_ahead(letter.at, next);
    }
    report.typed = Some(letter);
}

fn caret_ahead(typed: TextPlace, next: Option<&Step>) -> Pair<Px> {
    let cell = Wrapping(CELL);
    if let Some(Step::Show {
        shows: Shows::Text(letter),
        ..
    }) = next
    {
        Pair {
            x: cell * Wrapping(letter.at.column),
            y: cell * Wrapping(letter.at.row) - cell,
        }
    } else {
        Pair {
            x: cell,
            y: cell * Wrapping(typed.row) + cell,
        }
    }
}

pub(crate) fn letters_glow(state: &mut IntroState, report: &mut IntroReport) {
    state.glows.update(|glow| {
        if glow.left > 1 {
            return Some(Glow {
                left: glow.left.wrapping_sub(1),
                ..glow
            });
        }
        report.recoloured.push(Recoloured {
            at: glow.at,
            set: glow.next,
        });
        glow.next.after().map(|next| Glow {
            next,
            left: GLOW_HOLD,
            ..glow
        })
    });
}

impl IntroState {
    pub(crate) const fn begin_page(&mut self, page: PageScript, content: &IntroContent) {
        self.place_page(page);
        self.caret_at_home(content);
    }

    pub(crate) const fn place_page(&mut self, page: PageScript) {
        self.page = Some(ScriptPlace::start(page));
        self.click = ClickTurn::Off;
    }

    pub(crate) const fn caret_at_home(&mut self, content: &IntroContent) {
        self.caret = Some(Caret {
            place: content.caret_home,
            script: ScriptPlace::start(CaretScript::Steady),
        });
    }

    const fn page_waits(&mut self, wait: IntroStage) {
        self.stage = wait;
        self.caret_blinks();
    }

    const fn caret_blinks(&mut self) {
        if let Some(caret) = &mut self.caret {
            caret.script = ScriptPlace::start(CaretScript::Blinking);
        }
    }
}
