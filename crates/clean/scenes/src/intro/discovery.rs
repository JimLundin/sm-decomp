use crate::intro::state::{IntroStage, IntroState, Pan};
use serde::{Deserialize, Serialize};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::ReturnPage;
use crate::intro::report::{DiscoveryRequest, IntroEvent, IntroReport, ScenePicture};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoveryReply {
    Playing,
    ReadyForPageThree,
}

impl IntroState {
    pub(crate) fn discovery_begins(&mut self, content: &IntroContent, report: &mut IntroReport) {
        report
            .events
            .push(IntroEvent::PictureSelected(ScenePicture::Discovery));
        self.pan = Pan::AT_REST;
        self.text_gives_way(Crossing::IntoDiscovery, content, report);
        report
            .events
            .push(IntroEvent::Discovery(DiscoveryRequest::StartDiscovery));
    }
}

pub(crate) fn discovery_signals(
    state: &mut IntroState,
    reply: DiscoveryReply,
    report: &mut IntroReport,
) {
    if reply == DiscoveryReply::ReadyForPageThree {
        state.return_cued(IntroStage::Discovery, IntroStage::PageThreePending, report);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoveryPicture {
    Clear,
}

#[must_use]
pub fn discovery_picture_clear(
    previously_published: IntroStage,
    scene: &IntroState,
    report: &IntroReport,
) -> Option<DiscoveryPicture> {
    let returned = matches!(previously_published, IntroStage::OutOfDiscovery)
        && matches!(scene.stage, IntroStage::Text);
    let plain_text = report.events.contains(&IntroEvent::Layout(
        crate::intro::report::PictureLayout::PlainText,
    ));
    if returned && plain_text {
        Some(DiscoveryPicture::Clear)
    } else {
        None
    }
}

pub(crate) fn page_three_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    state.text_returns(ReturnPage::Three, content, report);
}
