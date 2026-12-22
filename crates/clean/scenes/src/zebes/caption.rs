use crate::zebes::content::{CaptionHolds, PixelPoint, SubtitleChoice, ZebesScene};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use types::Pair;

use crate::zebes::report::{ColourEffectRequest, Requests};
use crate::zebes::state::{CaptionAge, PictureMotion, ZebesPicture, ZebesStage, ZebesState};

const FLIGHT_START_POSE: PlanePose =
    PlanePose::at(PlaneAngle(32), PlaneZoom::held(16), Pair { x: 62, y: -112 });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptionCue {
    EnglishAppears,
    SubtitleAppears,
    CaptionDims,
    CaptionEnds,
    Holds,
}

const fn cue_at(age: u16, holds: CaptionHolds) -> CaptionCue {
    let english = holds.hidden_lead.get();
    let subtitle = english.saturating_add(holds.english_lead.get());
    let dims = subtitle.saturating_add(holds.full_caption.get());
    let ends = dims.saturating_add(holds.fading_caption.get());
    if age >= ends {
        CaptionCue::CaptionEnds
    } else if age == english {
        CaptionCue::EnglishAppears
    } else if age == subtitle {
        CaptionCue::SubtitleAppears
    } else if age == dims {
        CaptionCue::CaptionDims
    } else {
        CaptionCue::Holds
    }
}

#[must_use]
pub(crate) fn name_planet(
    state: &mut ZebesState,
    scene: &ZebesScene,
    subtitles: SubtitleChoice,
    age: CaptionAge,
) -> Requests {
    let caption = scene.caption;
    let next_age = age.0.saturating_add(1);
    state.stage = ZebesStage::Caption {
        age: CaptionAge(next_age),
    };
    match cue_at(next_age, caption.holds) {
        CaptionCue::EnglishAppears => {
            show(state, ZebesPicture::English, caption.english.anchor);
            Requests::colour_effect(ColourEffectRequest::CaptionBrightens(caption.brightening))
        }
        CaptionCue::SubtitleAppears => {
            if let (SubtitleChoice::WithJapanese, Some(japanese)) = (subtitles, caption.japanese) {
                show(state, ZebesPicture::Japanese, japanese.anchor);
            }
            Requests::NONE
        }
        CaptionCue::CaptionDims => {
            state.pictures[ZebesPicture::Japanese] = None;
            Requests::colour_effect(ColourEffectRequest::CaptionDims(caption.dimming))
        }
        CaptionCue::CaptionEnds => {
            flight_resumes(state);
            Requests::NONE
        }
        CaptionCue::Holds => Requests::NONE,
    }
}

fn show(state: &mut ZebesState, which: ZebesPicture, anchor: PixelPoint) {
    state.pictures[which] = Some(PictureMotion::placed(anchor));
}

fn flight_resumes(state: &mut ZebesState) {
    state.pictures[ZebesPicture::English] = None;
    state.pictures[ZebesPicture::Japanese] = None;
    state.pose = FLIGHT_START_POSE;
    state.stage = ZebesStage::Rightward;
}
