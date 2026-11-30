use types::Pair;
use types::explosion::{PlanePose, PlaneZoom, ScreenPoint, Subpixels};

const STATION_DRIFT: ScreenPoint = Pair {
    x: Subpixels::fraction(-1, 4),
    y: Subpixels::fraction(1, 16),
};

pub const fn drift(pose: &mut PlanePose) {
    pose.scroll = pose.scroll.plus(STATION_DRIFT);
}

pub const fn recede(pose: &mut PlanePose) {
    pose.zoom = PlaneZoom(pose.zoom.0.saturating_add(1));
}
