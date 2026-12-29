use crate::zebes::content::{CaptionHolds, PixelPoint, SubtitleChoice, ZebesScene};
use enum_map::EnumMap;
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

impl ZebesState {
    #[must_use]
    pub(crate) fn name_planet(
        &mut self,
        scene: &ZebesScene,
        subtitles: SubtitleChoice,
        CaptionAge(age): CaptionAge,
    ) -> Requests {
        let caption = scene.caption;
        let next_age = age.saturating_add(1);
        self.stage = ZebesStage::Caption {
            age: CaptionAge(next_age),
        };
        match (cue_at(next_age, caption.holds), subtitles, caption.japanese) {
            (CaptionCue::EnglishAppears, _, _) => {
                self.show(ZebesPicture::English, caption.english.anchor);
                Requests::colour_effect(ColourEffectRequest::CaptionBrightens(caption.brightening))
            }
            (CaptionCue::SubtitleAppears, SubtitleChoice::WithJapanese, Some(japanese)) => {
                self.show(ZebesPicture::Japanese, japanese.anchor);
                Requests::NONE
            }
            (CaptionCue::CaptionDims, _, _) => {
                self.pictures = placed(self.pictures, ZebesPicture::Japanese, None);
                Requests::colour_effect(ColourEffectRequest::CaptionDims(caption.dimming))
            }
            (CaptionCue::CaptionEnds, _, _) => {
                self.resume_flight();
                Requests::NONE
            }
            (CaptionCue::Holds | CaptionCue::SubtitleAppears, _, _) => Requests::NONE,
        }
    }

    fn show(&mut self, which: ZebesPicture, anchor: PixelPoint) {
        self.pictures = placed(self.pictures, which, Some(PictureMotion::placed(anchor)));
    }

    fn resume_flight(&mut self) {
        self.pictures = self.pictures.map(|picture, motion| match picture {
            ZebesPicture::English | ZebesPicture::Japanese => None,
            ZebesPicture::Planet | ZebesPicture::Stars(_) => motion,
        });
        self.pose = FLIGHT_START_POSE;
        self.stage = ZebesStage::Rightward;
    }
}

fn placed(
    pictures: EnumMap<ZebesPicture, Option<PictureMotion>>,
    which: ZebesPicture,
    motion: Option<PictureMotion>,
) -> EnumMap<ZebesPicture, Option<PictureMotion>> {
    pictures.map(|picture, current| if picture == which { motion } else { current })
}
