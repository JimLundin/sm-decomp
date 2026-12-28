use crate::explosion::state::{ExplosionScene, ExplosionStage, ExplosionState, PlaneView};
use render::plane::PlaneZoom;

use crate::explosion::events::{MapRegion, SceneEvent};
use crate::explosion::{bursts, plane};

const STATION_ZOOM_LIMIT: u16 = 640;
const DEPARTING_ZOOM: PlaneZoom = PlaneZoom::held(768);

impl ExplosionState {
    pub(super) fn advance_station(&mut self, scene: &ExplosionScene) -> Vec<SceneEvent> {
        if self.pose.zoom.get() < STATION_ZOOM_LIMIT {
            self.pose = plane::receding(self.pose);
            Vec::new()
        } else {
            self.pose = plane::drifted(self.pose);
            break_up(self, scene)
        }
    }
}

fn break_up(state: &mut ExplosionState, scene: &ExplosionScene) -> Vec<SceneEvent> {
    let center = bursts::screen_anchor(scene.pivot, state.pose.whole_pixels());
    bursts::launch_final(&mut state.bursts, center);
    state.pose.zoom = DEPARTING_ZOOM;
    state.view = PlaneView::Gunship;
    state.stage = ExplosionStage::Departing;
    Vec::from([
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
    ])
}
