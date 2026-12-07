use crate::intro::state::{IntroStage, IntroState, PageScript, Pan};
use serde::{Deserialize, Serialize};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::{text_gives_way, text_returns};
use crate::intro::report::{DiscoveryRequest, IntroEvent, IntroReport, ScenePicture};
use crate::intro::scene::return_cued;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoveryReply {
    Playing,
    ReadyForPageThree,
}

pub fn discovery_begins(state: &mut IntroState, content: &IntroContent, report: &mut IntroReport) {
    report
        .events
        .push(IntroEvent::PictureSelected(ScenePicture::Discovery));
    state.pan = Pan::AT_REST;
    text_gives_way(state, Crossing::IntoDiscovery, content, report);
    report
        .events
        .push(IntroEvent::Discovery(DiscoveryRequest::StartDiscovery));
}

pub fn discovery_signals(state: &mut IntroState, reply: DiscoveryReply, report: &mut IntroReport) {
    if reply == DiscoveryReply::ReadyForPageThree {
        return_cued(
            state,
            IntroStage::Discovery,
            IntroStage::PageThreePending,
            report,
        );
    }
}

pub fn page_three_begins(state: &mut IntroState, content: &IntroContent, report: &mut IntroReport) {
    text_returns(
        state,
        Crossing::OutOfDiscovery,
        PageScript::Three,
        content,
        report,
    );
}
