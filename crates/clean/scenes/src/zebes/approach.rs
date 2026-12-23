use core::num;

use render::plane::{PlaneAngle, PlanePose};
use types::Fixed;

use crate::hold::Rules;
use crate::zebes::hold;
use crate::zebes::state::{ZebesStage, ZebesState};
use render::CinematicView;

const SHIFT_Y: Fixed = num::Wrapping(8_192);
const SHIFT_X_APPROACHING: i32 = -32_768;
const SHIFT_X_RECEDING: i32 = 8_192;

const BANK_ZOOM: u16 = 1_152;
const RIGHTWARD_ZOOM_STEP: i16 = 4;
const BANKING_ZOOM_STEP: i16 = 16;
const BANKED_ANGLE: PlaneAngle = PlaneAngle(224);
const LEFT_BOUND: i16 = -128;
const LEFTWARD_ZOOM_STEP: i16 = 32;
const VANISH_ZOOM: u16 = 8_192;

fn drift(pose: &mut PlanePose, shift_x: i32) {
    pose.scroll.x += num::Wrapping(shift_x.cast_unsigned());
    pose.scroll.y += SHIFT_Y;
}

impl ZebesState {
    pub(crate) fn fly_rightward(&mut self) {
        let zoom = self.pose.zoom;
        drift(&mut self.pose, SHIFT_X_APPROACHING);
        if zoom.get() < BANK_ZOOM {
            self.pose.zoom = zoom.shifted(RIGHTWARD_ZOOM_STEP);
        } else {
            self.stage = ZebesStage::Banking;
        }
    }

    pub(crate) fn bank(&mut self) {
        drift(&mut self.pose, SHIFT_X_APPROACHING);
        if self.pose.whole_pixels().x < LEFT_BOUND {
            self.stage = ZebesStage::Leftward;
            return;
        }
        self.pose.zoom = self.pose.zoom.shifted(BANKING_ZOOM_STEP);
        if self.pose.angle != BANKED_ANGLE {
            self.pose.angle = self.pose.angle.turned(-1);
        }
    }

    pub(crate) fn fly_leftward(&mut self, rules: Rules) {
        let zoom = self.pose.zoom;
        drift(&mut self.pose, SHIFT_X_RECEDING);
        if zoom.get() < VANISH_ZOOM {
            self.pose.zoom = zoom.shifted(LEFTWARD_ZOOM_STEP);
        } else {
            self.view = CinematicView::SpritesOnly;
            self.stage = hold::hold_begins(rules);
        }
    }
}
