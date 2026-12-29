use crate::intro::state::{FightHide, FightVisibility, IntroStage, IntroState};
use serde::{Deserialize, Serialize};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::ReturnPage;
use crate::intro::report::{FlashbackRequest, IntroEvent, IntroReport};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightReply {
    Fighting,
    ReadyToReturn,
}

impl IntroState {
    pub(crate) fn battle_begins(&mut self, content: &IntroContent, report: &mut IntroReport) {
        report
            .events
            .push(IntroEvent::Flashback(FlashbackRequest::StartZebesFight));
        self.fight = FightVisibility::InFront;
        self.text_gives_way(Crossing::IntoFight, content, report);
    }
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
        state.return_cued(IntroStage::Fight, IntroStage::PageTwoPending, report);
    }
}

pub(crate) fn page_two_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    state.text_returns(ReturnPage::Two, content, report);
}
