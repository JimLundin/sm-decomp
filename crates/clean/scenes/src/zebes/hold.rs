use crate::hold::Rules;
use crate::zebes::state::ZebesStage;
use types::program::Frames;

#[must_use]
pub const fn hold_begins(rules: Rules) -> ZebesStage {
    ZebesStage::Still {
        hold: rules.hold_frames,
    }
}

#[must_use]
pub const fn hold(left: Frames) -> ZebesStage {
    match left.less_one() {
        Some(hold) => ZebesStage::Still { hold },
        None => ZebesStage::Sliding,
    }
}
