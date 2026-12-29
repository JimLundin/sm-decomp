use crate::zebes::content::ZebesScene;
use enum_map::EnumMap;
use render::CinematicView;
use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, ScreenLight, Way, fade};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use types::Pair;

use crate::zebes::report::{ColourEffectRequest, Requests, StartingPalette};
use crate::zebes::state::{
    CaptionAge, MosaicWidth, PictureMotion, QuarterBeat, ZebesPicture, ZebesStage, ZebesState,
};

const SETUP_POSE: PlanePose =
    PlanePose::at(PlaneAngle::SQUARE, PlaneZoom::AT_SIZE, Pair { x: 0, y: 0 });

const PLANET_VIEW_POSE: PlanePose =
    PlanePose::at(PlaneAngle(32), PlaneZoom::AT_SIZE, Pair { x: 128, y: -104 });

pub(crate) const GUNSHIP_APPEARS: FadeRow = FadeRow {
    way: Way::Brighten,
    step: Levels::ONE,
    pace: Pace {
        restart: FadeCount::ONE,
        due: Due::AtZero,
    },
    at_end: AtEnd::Settles,
};

impl ZebesState {
    #[must_use]
    pub(crate) fn begin_reveal(&mut self, scene: &ZebesScene) -> Requests {
        self.stage = ZebesStage::Revealing {
            fade: GUNSHIP_APPEARS.begins(),
            beat: QuarterBeat::AFTER_BEAT,
        };
        self.view = CinematicView::MosaicPage;
        self.light = ScreenLight::BLACK;
        self.mosaic = MosaicWidth::WIDEST;
        self.pose = SETUP_POSE;
        self.pictures = EnumMap::<ZebesPicture, Option<PictureMotion>>::default();
        Requests {
            pages: Some(scene.pages),
            colour_effect: Some(ColourEffectRequest::ReplaceActive {
                accent: scene.engine_accent,
                starting_palette: StartingPalette::ColoursOnScreen,
            }),
            handoff: None,
        }
    }

    pub(crate) fn reveal(&mut self, scene: &ZebesScene, count: FadeCount, beat: QuarterBeat) {
        let faded = fade(self.light, count, GUNSHIP_APPEARS);
        let on_beat = beat == QuarterBeat::ON_BEAT;
        let mosaic = if on_beat {
            self.mosaic.finer()
        } else {
            self.mosaic
        };
        self.light = faded.light;
        self.mosaic = mosaic;
        if on_beat && faded.light == ScreenLight::FULL && mosaic == MosaicWidth::SINGLE_PIXEL {
            self.planet_appears(scene);
        } else {
            self.stage = ZebesStage::Revealing {
                fade: faded.count,
                beat: beat.next(),
            };
        }
    }

    fn planet_appears(&mut self, scene: &ZebesScene) {
        let shown = self.pictures;
        self.view = CinematicView::ShipWithSprites;
        self.pictures =
            EnumMap::<ZebesPicture, Option<PictureMotion>>::from_fn(|kind| match kind {
                ZebesPicture::Planet => Some(PictureMotion::placed(scene.planet.planet.anchor)),
                ZebesPicture::Stars(field) => Some(PictureMotion::placed(
                    scene.planet.star_fields[field].anchor,
                )),
                ZebesPicture::English | ZebesPicture::Japanese => shown[kind],
            });
        self.pose = PLANET_VIEW_POSE;
        self.stage = ZebesStage::Caption { age: CaptionAge(0) };
    }
}
