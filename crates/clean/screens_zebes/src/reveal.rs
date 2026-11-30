use types::Pair;
use types::plane::{PlaneAngle, PlanePose, PlaneZoom};
use types::zebes::ZebesScene;

use crate::report::{ColourEffectRequest, Requests, StartingPalette};
use crate::state::{
    Brightness, CaptionAge, FadeWait, FlightView, MosaicWidth, PictureMotion, PlacedPictures,
    QuarterBeat, ScenePicture, ZebesStage, ZebesState,
};

const SETUP_POSE: PlanePose =
    PlanePose::at(PlaneAngle::SQUARE, PlaneZoom::AT_SIZE, Pair { x: 0, y: 0 });

const PLANET_VIEW_POSE: PlanePose =
    PlanePose::at(PlaneAngle(32), PlaneZoom::AT_SIZE, Pair { x: 128, y: -104 });

#[must_use]
pub fn begin_reveal(state: &mut ZebesState, scene: &ZebesScene) -> Requests {
    *state = ZebesState {
        stage: ZebesStage::Revealing {
            fade: FadeWait::OneFrame,
            beat: QuarterBeat::AFTER_BEAT,
        },
        view: FlightView::MosaicPage,
        light: Brightness::Blanked,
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

pub fn reveal(state: &mut ZebesState, scene: &ZebesScene, fade: FadeWait, beat: QuarterBeat) {
    let fade = brighten(&mut state.light, fade);
    let on_beat = beat == QuarterBeat::ON_BEAT;
    if on_beat {
        state.mosaic = state.mosaic.finer();
    }
    if on_beat && state.light == Brightness::FULL && state.mosaic == MosaicWidth::SINGLE_PIXEL {
        planet_appears(state, scene);
    } else {
        state.stage = ZebesStage::Revealing {
            fade,
            beat: beat.next(),
        };
    }
}

fn brighten(light: &mut Brightness, fade: FadeWait) -> FadeWait {
    if fade == FadeWait::OneFrame || *light == Brightness::FULL {
        return FadeWait::Elapsed;
    }
    *light = light.brighter();
    if *light == Brightness::FULL {
        FadeWait::Elapsed
    } else {
        FadeWait::OneFrame
    }
}

fn planet_appears(state: &mut ZebesState, scene: &ZebesScene) {
    state.view = FlightView::ShipAndSprites;
    state.pictures[ScenePicture::Planet] = Some(PictureMotion::placed(scene.planet.planet.anchor));
    for (field, placed) in &scene.planet.star_fields {
        state.pictures[ScenePicture::Stars(field)] = Some(PictureMotion::placed(placed.anchor));
    }
    state.pose = PLANET_VIEW_POSE;
    state.stage = ZebesStage::Caption { age: CaptionAge(0) };
}
