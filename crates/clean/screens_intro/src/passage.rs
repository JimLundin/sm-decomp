use core::num::Wrapping;

use types::intro::{IntroState, PageScript};
use types::{Pair, Px};

use crate::content::IntroContent;
use crate::dissolve::{Crossing, dissolve_begins};
use crate::pages::begin_page;
use crate::report::{IntroEvent, PictureLayout, Report, TextTiles};

const CARET_OFFSCREEN: Pair<Px> = Pair {
    x: Wrapping(8),
    y: Wrapping(248),
};

pub fn text_gives_way(
    state: &mut IntroState,
    crossing: Crossing,
    content: &IntroContent,
    report: &mut Report,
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

pub fn text_returns(
    state: &mut IntroState,
    crossing: Crossing,
    page: PageScript,
    content: &IntroContent,
    report: &mut Report,
) {
    state.stage = crossing.stage();
    begin_page(state, page, content);
    report.events.extend([
        IntroEvent::Layout(PictureLayout::SplitBlend),
        IntroEvent::TextUpdates(TextTiles::Resumed),
    ]);
    let black = &content.sets[crossing.sets()].brightens;
    dissolve_begins(state, content, black, report);
}
