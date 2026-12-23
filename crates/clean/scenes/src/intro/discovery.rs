use crate::intro::state::{IntroStage, IntroState, Pan};
use serde::{Deserialize, Serialize};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::{ReturnPage, text_gives_way, text_returns};
use crate::intro::report::{DiscoveryRequest, IntroEvent, IntroReport, ScenePicture};
use crate::intro::scene::return_cued;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoveryReply {
    Playing,
    ReadyForPageThree,
}

pub(crate) fn discovery_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    report
        .events
        .push(IntroEvent::PictureSelected(ScenePicture::Discovery));
    state.pan = Pan::AT_REST;
    text_gives_way(state, Crossing::IntoDiscovery, content, report);
    report
        .events
        .push(IntroEvent::Discovery(DiscoveryRequest::StartDiscovery));
}

pub(crate) fn discovery_signals(
    state: &mut IntroState,
    reply: DiscoveryReply,
    report: &mut IntroReport,
) {
    if reply == DiscoveryReply::ReadyForPageThree {
        return_cued(
            state,
            IntroStage::Discovery,
            IntroStage::PageThreePending,
            report,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscoveryPictureClear;

#[must_use]
pub fn discovery_picture_clear(
    previously_published: IntroStage,
    scene: &IntroState,
    report: &IntroReport,
) -> Option<DiscoveryPictureClear> {
    let returned = matches!(previously_published, IntroStage::OutOfDiscovery)
        && matches!(scene.stage, IntroStage::Text);
    let plain_text = report.events.contains(&IntroEvent::Layout(
        crate::intro::report::PictureLayout::PlainText,
    ));
    if returned && plain_text {
        Some(DiscoveryPictureClear)
    } else {
        None
    }
}

pub(crate) fn page_three_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    text_returns(state, ReturnPage::Three, content, report);
}
