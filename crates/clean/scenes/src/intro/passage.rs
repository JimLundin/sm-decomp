use core::num::Wrapping;

use crate::intro::state::{IntroState, PageScript};
use types::{Pair, Px};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::{Crossing, dissolve_begins};
use crate::intro::pages::begin_page;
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
    dissolve_begins(state, content, black, report);
}

#[derive(Clone, Copy)]
pub(crate) enum ReturnPage {
    Two,
    Three,
    Four,
}

pub(crate) fn text_returns(
    state: &mut IntroState,
    page: ReturnPage,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    let (crossing, next_page) = match page {
        ReturnPage::Two => (Crossing::OutOfFight, PageScript::Two),
        ReturnPage::Three => (Crossing::OutOfDiscovery, PageScript::Three),
        ReturnPage::Four => (Crossing::OutOfDelivery, PageScript::Four),
    };
    state.stage = crossing.stage();
    begin_page(state, next_page, content);
    report.events.extend([
        IntroEvent::Layout(PictureLayout::SplitBlend),
        IntroEvent::TextUpdates(TextTiles::Resumed),
    ]);
    let black = &content.sets[crossing.sets()].brightens;
    dissolve_begins(state, content, black, report);
}
