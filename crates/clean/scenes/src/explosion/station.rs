use crate::explosion::state::{ExplosionScene, ExplosionStage, ExplosionState, PlaneView};
use render::plane::PlaneZoom;

use crate::explosion::events::{MapRegion, SceneEvent};
use crate::explosion::{bursts, plane};

const STATION_ZOOM_LIMIT: u16 = 640;
const DEPARTING_ZOOM: PlaneZoom = PlaneZoom::held(768);

pub(crate) fn recede_or_break(
    state: &mut ExplosionState,
    scene: &ExplosionScene,
) -> Vec<SceneEvent> {
    let start_zoom = state.pose.zoom.get();
    plane::drift(&mut state.pose);
    if start_zoom < STATION_ZOOM_LIMIT {
        plane::recede(&mut state.pose);
        Vec::new()
    } else {
        break_up(state, scene)
    }
}

fn break_up(state: &mut ExplosionState, scene: &ExplosionScene) -> Vec<SceneEvent> {
    let center = bursts::screen_anchor(scene.pivot, state.pose.whole_pixels());
    bursts::launch_final(&mut state.bursts, center);
    state.pose.zoom = DEPARTING_ZOOM;
    state.view = PlaneView::Gunship;
    state.stage = ExplosionStage::Departing;
    vec![
        SceneEvent::StartStationFlash {
            style: scene.flash_style.clone(),
            center,
        },
        SceneEvent::InstallMapDrawing {
            drawing: scene.ship_front.clone(),
            region: MapRegion::Upper,
        },
        SceneEvent::InstallMapDrawing {
            drawing: scene.empty_drawing.clone(),
            region: MapRegion::Lower,
        },
    ]
}
