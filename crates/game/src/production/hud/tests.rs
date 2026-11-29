use super::*;

#[test]
fn hud_shape_remains_pinned() {
    assert_eq!(canonical::model::pin_holds::<HudPin>(), Ok(()));
}
