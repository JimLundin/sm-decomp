use core::num;

use render::plane::PlanePose;
use types::{Fixed, Pair};

const STATION_DRIFT_X: i32 = -16_384;
const STATION_DRIFT_Y: u32 = 4_096;
const STATION_DRIFT: Pair<Fixed> = Pair {
    x: num::Wrapping(STATION_DRIFT_X.cast_unsigned()),
    y: num::Wrapping(STATION_DRIFT_Y),
};

pub(super) fn drifted(pose: PlanePose) -> PlanePose {
    PlanePose {
        scroll: Pair {
            x: pose.scroll.x + STATION_DRIFT.x,
            y: pose.scroll.y + STATION_DRIFT.y,
        },
        ..pose
    }
}

pub(super) fn receding(pose: PlanePose) -> PlanePose {
    let drifting = drifted(pose);
    PlanePose {
        zoom: drifting.zoom.shifted(1),
        ..drifting
    }
}
