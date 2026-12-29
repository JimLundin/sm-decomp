use core::num::Wrapping;

use crate::intro::dissolve::is_dissolve_beat;
use crate::intro::scene::SETTLED_PICTURE_HEIGHT;
use crate::intro::state::{Baby, IntroStage, IntroState};
use types::Pair;

impl IntroState {
    pub(super) fn move_baby(&mut self) {
        self.hide_baby();
        self.raise_baby();
        self.pan_to_baby();
    }

    const fn hide_baby(&mut self) {
        let leaving = matches!(self.stage, IntroStage::ToText | IntroStage::OutOfDelivery);
        if leaving && self.dissolve == 0 {
            self.baby = None;
        }
    }

    fn raise_baby(&mut self) {
        if self.stage == IntroStage::ToScene
            && is_dissolve_beat(self.dissolve)
            && self.height < SETTLED_PICTURE_HEIGHT
        {
            self.lift_baby();
        }
    }

    fn lift_baby(&mut self) {
        if let Some(baby) = self.baby {
            let Pair { x, y } = baby.place;
            self.height = self.height.wrapping_add(1);
            self.baby = Some(Baby {
                place: Pair {
                    x,
                    y: y - Wrapping(1),
                },
                ..baby
            });
        }
    }

    fn pan_to_baby(&mut self) {
        if self.stage == IntroStage::IntoDelivery && is_dissolve_beat(self.dissolve) {
            self.follow_baby();
        }
    }

    fn follow_baby(&mut self) {
        if let Some((baby, narrower)) = self.baby.zip(self.pan.narrower()) {
            let Pair { x, y } = baby.place;
            self.pan = narrower;
            self.baby = Some(Baby {
                place: Pair {
                    x: x + Wrapping(1),
                    y,
                },
                ..baby
            });
        }
    }
}
