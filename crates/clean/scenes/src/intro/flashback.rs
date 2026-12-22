use crate::intro::state::{FightHide, FightVisibility, IntroStage, IntroState};
use serde::{Deserialize, Serialize};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::{ReturnPage, text_gives_way, text_returns};
use crate::intro::report::{FlashbackRequest, IntroEvent, IntroReport};
use crate::intro::scene::return_cued;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightReply {
    Fighting,
    ReadyToReturn,
}

pub(crate) fn battle_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    report
        .events
        .push(IntroEvent::Flashback(FlashbackRequest::StartZebesFight));
    state.fight = FightVisibility::InFront;
    text_gives_way(state, Crossing::IntoFight, content, report);
}

#[must_use]
pub(crate) fn hide_asked_in(stage_step: &IntroReport) -> FightHide {
    let hide = IntroEvent::Flashback(FlashbackRequest::HideFightSamusAndShots);
    if stage_step.events.contains(&hide) {
        FightHide::Asked
    } else {
        FightHide::NotAsked
    }
}

pub(crate) fn fight_signals(state: &mut IntroState, reply: FightReply, report: &mut IntroReport) {
    if reply == FightReply::ReadyToReturn {
        return_cued(state, IntroStage::Fight, IntroStage::PageTwoPending, report);
    }
}

pub(crate) fn page_two_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    text_returns(state, ReturnPage::Two, content, report);
}
