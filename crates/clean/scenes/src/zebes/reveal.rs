use crate::zebes::content::ZebesScene;
use render::CinematicView;
use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, ScreenLight, Way, fade};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use types::Pair;

use crate::zebes::report::{ColourEffectRequest, Requests, StartingPalette};
use crate::zebes::state::{
    CaptionAge, MosaicWidth, PictureMotion, PlacedPictures, QuarterBeat, ZebesPicture, ZebesStage,
    ZebesState,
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

#[must_use]
pub(crate) fn begin_reveal(state: &mut ZebesState, scene: &ZebesScene) -> Requests {
    *state = ZebesState {
        stage: ZebesStage::Revealing {
            fade: GUNSHIP_APPEARS.begins(),
            beat: QuarterBeat::AFTER_BEAT,
        },
        view: CinematicView::MosaicPage,
        light: ScreenLight::BLACK,
        mosaic: MosaicWidth::WIDEST,
        pose: SETUP_POSE,
        pictures: PlacedPictures::default(),
    };
    Requests {
        pages: Some(scene.pages),
        colour_effect: Some(ColourEffectRequest::ReplaceActive {
            accent: scene.engine_accent,
            starting_palette: StartingPalette::ColoursOnScreen,
        }),
        handoff: None,
    }
}

pub(crate) fn reveal(
    state: &mut ZebesState,
    scene: &ZebesScene,
    count: FadeCount,
    beat: QuarterBeat,
) {
    let faded = fade(state.light, count, GUNSHIP_APPEARS);
    let on_beat = beat == QuarterBeat::ON_BEAT;
    let mosaic = if on_beat {
        state.mosaic.finer()
    } else {
        state.mosaic
    };
    let revealing = ZebesState {
        light: faded.light,
        mosaic,
        ..*state
    };
    *state = if on_beat && faded.light == ScreenLight::FULL && mosaic == MosaicWidth::SINGLE_PIXEL {
        planet_appears(revealing, scene)
    } else {
        ZebesState {
            stage: ZebesStage::Revealing {
                fade: faded.count,
                beat: beat.next(),
            },
            ..revealing
        }
    };
}

fn planet_appears(state: ZebesState, scene: &ZebesScene) -> ZebesState {
    let pictures = PlacedPictures::from_fn(|kind| match kind {
        ZebesPicture::Planet => Some(PictureMotion::placed(scene.planet.planet.anchor)),
        ZebesPicture::Stars(field) => Some(PictureMotion::placed(
            scene.planet.star_fields[field].anchor,
        )),
        ZebesPicture::English | ZebesPicture::Japanese => state.pictures[kind],
    });
    ZebesState {
        view: CinematicView::ShipAndSprites,
        pictures,
        pose: PLANET_VIEW_POSE,
        stage: ZebesStage::Caption { age: CaptionAge(0) },
        ..state
    }
}
