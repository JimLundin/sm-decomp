use crate::hold::HoldFrames;
use crate::hold::Rules;
use crate::zebes::state::ZebesStage;

#[must_use]
pub const fn hold_begins(rules: Rules) -> ZebesStage {
    ZebesStage::Still {
        hold: rules.hold_frames,
    }
}

#[must_use]
pub const fn hold(left: HoldFrames) -> ZebesStage {
    match left.counted_down() {
        Some(hold) => ZebesStage::Still { hold },
        None => ZebesStage::Sliding,
    }
}
