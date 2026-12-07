use crate::intro::state::{FightHide, FightVisibility, IntroStage, IntroState, PageScript};
use serde::{Deserialize, Serialize};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::{text_gives_way, text_returns};
use crate::intro::report::{FlashbackRequest, IntroEvent, Report};
use crate::intro::scene::return_cued;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightReply {
    Fighting,
    ReadyToReturn,
}

pub fn battle_begins(state: &mut IntroState, content: &IntroContent, report: &mut Report) {
    report
        .events
        .push(IntroEvent::Flashback(FlashbackRequest::StartZebesFight));
    state.fight = FightVisibility::InFront;
    text_gives_way(state, Crossing::IntoFight, content, report);
}

#[must_use]
pub fn hide_asked_in(stage_step: &Report) -> FightHide {
    let hide = IntroEvent::Flashback(FlashbackRequest::HideFightSamusAndShots);
    if stage_step.events.contains(&hide) {
        FightHide::Asked
    } else {
        FightHide::NotAsked
    }
}

pub fn fight_signals(state: &mut IntroState, reply: FightReply, report: &mut Report) {
    if reply == FightReply::ReadyToReturn {
        return_cued(state, IntroStage::Fight, IntroStage::PageTwoPending, report);
    }
}

pub fn page_two_begins(state: &mut IntroState, content: &IntroContent, report: &mut Report) {
    text_returns(
        state,
        Crossing::OutOfFight,
        PageScript::Two,
        content,
        report,
    );
}
