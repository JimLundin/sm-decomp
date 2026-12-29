use core::num::Wrapping;

use crate::intro::state::{Caret, IntroState, PageScript};
use types::{Pair, Px};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::report::{IntroEvent, IntroReport, PictureLayout, TextTiles};

const CARET_OFFSCREEN: Pair<Px> = Pair {
    x: Wrapping(8),
    y: Wrapping(248),
};

#[derive(Clone, Copy)]
pub(crate) enum ReturnPage {
    Two,
    Three,
    Four,
}

struct TextReturn {
    crossing: Crossing,
    page: PageScript,
}

impl ReturnPage {
    const fn text_return(self) -> TextReturn {
        match self {
            Self::Two => TextReturn {
                crossing: Crossing::OutOfFight,
                page: PageScript::Two,
            },
            Self::Three => TextReturn {
                crossing: Crossing::OutOfDiscovery,
                page: PageScript::Three,
            },
            Self::Four => TextReturn {
                crossing: Crossing::OutOfDelivery,
                page: PageScript::Four,
            },
        }
    }
}

impl IntroState {
    pub(crate) fn text_gives_way(
        &mut self,
        crossing: Crossing,
        content: &IntroContent,
        report: &mut IntroReport,
    ) {
        self.stage = crossing.stage();
        self.caret = self.caret.map(|caret| Caret {
            place: CARET_OFFSCREEN,
            ..caret
        });
        report
            .events
            .push(IntroEvent::Layout(PictureLayout::SplitBlend));
        let black = &content.sets[crossing.sets()].brightens;
        self.dissolve_begins(content, black, report);
    }

    pub(crate) fn text_returns(
        &mut self,
        page: ReturnPage,
        content: &IntroContent,
        report: &mut IntroReport,
    ) {
        let next = page.text_return();
        self.stage = next.crossing.stage();
        self.begin_page(next.page, content);
        report.events.extend([
            IntroEvent::Layout(PictureLayout::SplitBlend),
            IntroEvent::TextUpdates(TextTiles::Resumed),
        ]);
        let black = &content.sets[next.crossing.sets()].brightens;
        self.dissolve_begins(content, black, report);
    }
}
