use crate::explosion::state::{ExplosionScene, ExplosionStage, ExplosionState, PlaneView};
use render::plane::{PlanePose, PlaneZoom};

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
            self.break_up(scene)
        }
    }

    fn break_up(&mut self, scene: &ExplosionScene) -> Vec<SceneEvent> {
        let center = bursts::screen_anchor(scene.pivot, self.pose.whole_pixels());
        bursts::launch_final(&mut self.bursts, center);
        let pose = self.pose;
        self.pose = PlanePose {
            zoom: DEPARTING_ZOOM,
            ..pose
        };
        self.view = PlaneView::Gunship;
        self.stage = ExplosionStage::Departing;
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
}
