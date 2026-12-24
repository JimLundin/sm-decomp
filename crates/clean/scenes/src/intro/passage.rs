use core::num::Wrapping;

use crate::intro::state::{IntroState, PageScript};
use types::{Pair, Px};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::report::{IntroEvent, IntroReport, PictureLayout, TextTiles};

const CARET_OFFSCREEN: Pair<Px> = Pair {
    x: Wrapping(8),
    y: Wrapping(248),
};

pub(crate) fn text_gives_way(
    state: &mut IntroState,
    crossing: Crossing,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    state.stage = crossing.stage();
    if let Some(caret) = &mut state.caret {
        caret.place = CARET_OFFSCREEN;
    }
    report
        .events
        .push(IntroEvent::Layout(PictureLayout::SplitBlend));
    let black = &content.sets[crossing.sets()].brightens;
    state.dissolve_begins(content, black, report);
}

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

pub(crate) fn text_returns(
    state: &mut IntroState,
    page: ReturnPage,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    let next = match page {
        ReturnPage::Two => TextReturn {
            crossing: Crossing::OutOfFight,
            page: PageScript::Two,
        },
        ReturnPage::Three => TextReturn {
            crossing: Crossing::OutOfDiscovery,
            page: PageScript::Three,
        },
        ReturnPage::Four => TextReturn {
            crossing: Crossing::OutOfDelivery,
            page: PageScript::Four,
        },
    };
    state.stage = next.crossing.stage();
    state.begin_page(next.page, content);
    report.events.extend([
        IntroEvent::Layout(PictureLayout::SplitBlend),
        IntroEvent::TextUpdates(TextTiles::Resumed),
    ]);
    let black = &content.sets[next.crossing.sets()].brightens;
    state.dissolve_begins(content, black, report);
}
