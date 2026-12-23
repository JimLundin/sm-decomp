use core::num::Wrapping;

use crate::intro::state::{Baby, BabyScript, IntroState, Pan, ScriptPlace};
use types::{Pair, Px};

use crate::intro::content::IntroContent;
use crate::intro::dissolve::Crossing;
use crate::intro::passage::{ReturnPage, text_gives_way, text_returns};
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

struct BabySceneOpening {
    picture: ScenePicture,
    crossing: Crossing,
    pan: Pan,
    height: i16,
    baby: Baby,
}

impl BabyScript {
    const fn opening(self) -> BabySceneOpening {
        match self {
            Self::Delivery => BabySceneOpening {
                picture: ScenePicture::Delivery,
                crossing: Crossing::IntoDelivery,
                pan: Pan::WIDEST,
                height: DELIVERY_HEIGHT,
                baby: baby_at_start(self, DELIVERY_BABY_PLACE),
            },
            Self::Examination => BabySceneOpening {
                picture: ScenePicture::Examination,
                crossing: Crossing::ToScene,
                pan: Pan::AT_REST,
                height: EXAMINATION_HEIGHT,
                baby: baby_at_start(self, EXAMINATION_BABY_PLACE),
            },
        }
    }
}

impl IntroState {
    pub(crate) fn begin_baby_scene(
        &mut self,
        script: BabyScript,
        content: &IntroContent,
        report: &mut IntroReport,
    ) {
        let opening = script.opening();
        report
            .events
            .push(IntroEvent::PictureSelected(opening.picture));
        self.pan = opening.pan;
        self.height = opening.height;
        self.baby = Some(opening.baby);
        text_gives_way(self, opening.crossing, content, report);
    }
}

pub(crate) fn page_four_begins(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    text_returns(state, ReturnPage::Four, content, report);
}

const fn baby_at_start(script: BabyScript, place: Pair<Px>) -> Baby {
    Baby {
        place,
        script: ScriptPlace::start(script),
    }
}
