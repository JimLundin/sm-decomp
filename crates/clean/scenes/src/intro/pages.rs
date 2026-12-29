use core::num::Wrapping;

use crate::intro::state::{
    Caret, CaretScript, ClickTurn, ColourSet, EyesScript, Glow, IntroStage, IntroState, PageScript,
    ScriptPlace, TextPlace,
};
use sound::{CueId, EffectOffer, MusicRequest};
use types::{Pair, Px};

use crate::fade_rhythm::Rules;
use crate::intro::content::IntroContent;
use crate::intro::report::{IntroEvent, IntroReport, Recoloured};
use crate::intro::script::{Letter, Shows, Signal, Step};

const CELL: u16 = 8;
const GLOW_HOLD: u16 = 5;
const SPACE: char = ' ';

fn caret_ahead(typed: TextPlace, next: Option<&Step>) -> Pair<Px> {
    let cell = Wrapping(CELL);
    match next {
        Some(Step::Show {
            shows: Shows::Text(letter),
            ..
        }) => Pair {
            x: cell * Wrapping(letter.at.column),
            y: cell * Wrapping(letter.at.row) - cell,
        },
        _ => Pair {
            x: cell,
            y: cell * Wrapping(typed.row) + cell,
        },
    }
}

impl IntroState {
    pub(crate) fn letters_glow(&mut self, report: &mut IntroReport) {
        self.glows = self
            .glows
            .updated(|glow| glowed(glow, &mut report.recoloured));
    }
}

fn glowed(glow: Glow, recoloured: &mut Vec<Recoloured>) -> Option<Glow> {
    if glow.left > 1 {
        Some(Glow {
            left: glow.left.wrapping_sub(1),
            ..glow
        })
    } else {
        recoloured.push(Recoloured {
            at: glow.at,
            set: glow.next,
        });
        glow.next.after().map(|next| Glow {
            next,
            left: GLOW_HOLD,
            ..glow
        })
    }
}

impl IntroState {
    pub(crate) fn page_five_begins(&mut self, content: &IntroContent, report: &mut IntroReport) {
        self.stage = IntroStage::ToText;
        self.begin_page(PageScript::Five, content);
        self.dissolve_begins(content, &content.text, report);
    }

    pub(crate) fn press_turns_page(&mut self, content: &IntroContent, report: &mut IntroReport) {
        self.stage = IntroStage::Text;
        report.events.push(IntroEvent::TextCleared);
        self.begin_page(PageScript::Six, content);
        self.eyes = Some(ScriptPlace::start(EyesScript::Staring));
        report.music.push(MusicRequest::stop());
    }

    pub(crate) fn take_signal(&mut self, signal: Signal, rules: Rules, report: &mut IntroReport) {
        match (signal, self.stage) {
            (Signal::PageFive, IntroStage::Scene) => self.stage = IntroStage::ToPageFive,
            (Signal::PageFive, _) => {}
            (Signal::PageFour, _) => {
                self.return_cued(IntroStage::Delivery, IntroStage::PageFourPending, report);
            }
            (Signal::WaitForPress, _) => self.page_waits(IntroStage::WaitingForPress),
            (Signal::WaitForPressThenFight, _) => self.page_waits(IntroStage::PageOneWaits),
            (Signal::WaitForDiscovery, _) => self.page_waits(IntroStage::PageTwoWaits),
            (Signal::WaitForDelivery, _) => self.page_waits(IntroStage::PageThreeWaits),
            (Signal::WaitForExamination, _) => self.page_waits(IntroStage::PageFourWaits),
            (Signal::CaretBlinks, _) => self.caret_blinks(),
            (Signal::Finish, _) => {
                self.stage = IntroStage::FadingOut;
                self.fade = rules.rhythm;
            }
        }
    }

    pub(crate) fn letter_is_typed(
        &mut self,
        letter: Letter,
        next: Option<&Step>,
        report: &mut IntroReport,
    ) {
        self.click = self.click.turned();
        if self.click == ClickTurn::On && letter.glyph != SPACE {
            report
                .events
                .push(IntroEvent::Effect(EffectOffer::usual(CueId::IntroClick)));
        }
        self.glows = self.glows.placed(Glow {
            at: letter.at,
            next: ColourSet::FIRST,
            left: 1,
        });
        self.caret = self.caret.map(|caret| Caret {
            place: caret_ahead(letter.at, next),
            ..caret
        });
        report.type_letter(letter);
    }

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
        self.caret = match self.caret {
            Some(caret) => Some(Caret {
                script: ScriptPlace::start(CaretScript::Blinking),
                ..caret
            }),
            None => None,
        };
    }
}
