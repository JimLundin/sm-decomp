use core::num;

use render::plane::{PlaneAngle, PlanePose};
use types::{Fixed, Pair};

use crate::hold::Rules;
use crate::zebes::hold;
use crate::zebes::state::{ZebesStage, ZebesState};
use render::CinematicView;

const SHIFT_Y: Fixed = num::Wrapping(8_192);
const SHIFT_X_APPROACHING: i32 = -32_768;
const APPROACH_DRIFT: Pair<Fixed> = Pair {
    x: num::Wrapping(SHIFT_X_APPROACHING.cast_unsigned()),
    y: SHIFT_Y,
};

const RIGHTWARD: ZoomLeg = ZoomLeg {
    drift_per_frame: APPROACH_DRIFT,
    zoom_limit: 1_152,
    zoom_per_frame: 4,
};

const LEFTWARD: ZoomLeg = ZoomLeg {
    drift_per_frame: Pair {
        x: num::Wrapping(8_192),
        y: SHIFT_Y,
    },
    zoom_limit: 8_192,
    zoom_per_frame: 32,
};

const BANKING_ZOOM_STEP: i16 = 16;
const BANKED_ANGLE: PlaneAngle = PlaneAngle(224);
const LEFT_BOUND: i16 = -128;
const BANKING_ANGLE_STEP: i8 = -1;

struct ZoomLeg {
    drift_per_frame: Pair<Fixed>,
    zoom_limit: u16,
    zoom_per_frame: i16,
}

struct ZoomBeat {
    pose: PlanePose,
    progress: ZoomProgress,
}

enum ZoomProgress {
    Flying,
    AtLimit,
}

impl ZoomLeg {
    fn advance(&self, pose: PlanePose) -> ZoomBeat {
        let drifted_pose = drifted(pose, self.drift_per_frame);
        if drifted_pose.zoom.get() < self.zoom_limit {
            ZoomBeat {
                pose: PlanePose {
                    zoom: drifted_pose.zoom.shifted(self.zoom_per_frame),
                    ..drifted_pose
                },
                progress: ZoomProgress::Flying,
            }
        } else {
            ZoomBeat {
                pose: drifted_pose,
                progress: ZoomProgress::AtLimit,
            }
        }
    }
}

fn drifted(pose: PlanePose, shift: Pair<Fixed>) -> PlanePose {
    PlanePose {
        scroll: Pair {
            x: pose.scroll.x + shift.x,
            y: pose.scroll.y + shift.y,
        },
        ..pose
    }
}

fn banked(pose: PlanePose) -> PlanePose {
    PlanePose {
        zoom: pose.zoom.shifted(BANKING_ZOOM_STEP),
        angle: if pose.angle == BANKED_ANGLE {
            pose.angle
        } else {
            pose.angle.turned(BANKING_ANGLE_STEP)
        },
        scroll: pose.scroll,
    }
}

impl ZebesState {
    pub(crate) fn fly_rightward(&mut self) {
        let beat = RIGHTWARD.advance(self.pose);
        self.pose = beat.pose;
        if matches!(beat.progress, ZoomProgress::AtLimit) {
            self.stage = ZebesStage::Banking;
        }
    }

    pub(crate) fn bank(&mut self) {
        let pose = drifted(self.pose, APPROACH_DRIFT);
        if pose.whole_pixels().x < LEFT_BOUND {
            self.pose = pose;
            self.stage = ZebesStage::Leftward;
        } else {
            self.pose = banked(pose);
        }
    }

    pub(crate) fn fly_leftward(&mut self, rules: Rules) {
        let beat = LEFTWARD.advance(self.pose);
        self.pose = beat.pose;
        if matches!(beat.progress, ZoomProgress::AtLimit) {
            self.view = CinematicView::SpritesOnly;
            self.stage = hold::hold_begins(rules);
        }
    }
}
