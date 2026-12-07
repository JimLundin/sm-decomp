use core::num::Wrapping;

use crate::intro::state::{Baby, BabyScript, IntroState, PageScript, Pan, ScriptPlace};
use types::{Pair, Px};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::{text_gives_way, text_returns};
use crate::intro::report::{IntroEvent, IntroReport, ScenePicture};

const DELIVERY_HEIGHT: i16 = 8;
const DELIVERY_BABY_PLACE: Pair<Px> = Pair {
    x: Wrapping(84),
    y: Wrapping(139),
};
const EXAMINATION_HEIGHT: i16 = -24;
const EXAMINATION_BABY_PLACE: Pair<Px> = Pair {
    x: Wrapping(112),
    y: Wrapping(111),
};

pub fn delivery_begins(state: &mut IntroState, content: &IntroContent, report: &mut IntroReport) {
    report
        .events
        .push(IntroEvent::PictureSelected(ScenePicture::Delivery));
    state.pan = Pan::WIDEST;
    state.height = DELIVERY_HEIGHT;
    state.baby = Some(baby_at_start(BabyScript::Delivery, DELIVERY_BABY_PLACE));
    text_gives_way(state, Crossing::IntoDelivery, content, report);
}

pub fn page_four_begins(state: &mut IntroState, content: &IntroContent, report: &mut IntroReport) {
    text_returns(
        state,
        Crossing::OutOfDelivery,
        PageScript::Four,
        content,
        report,
    );
}

pub fn examination_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    report
        .events
        .push(IntroEvent::PictureSelected(ScenePicture::Examination));
    state.pan = Pan::AT_REST;
    state.height = EXAMINATION_HEIGHT;
    state.baby = Some(baby_at_start(
        BabyScript::Examination,
        EXAMINATION_BABY_PLACE,
    ));
    text_gives_way(state, Crossing::ToScene, content, report);
}

const fn baby_at_start(script: BabyScript, place: Pair<Px>) -> Baby {
    Baby {
        place,
        script: ScriptPlace::start(script),
    }
}
