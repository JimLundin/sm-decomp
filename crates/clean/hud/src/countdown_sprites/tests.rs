use render::sprite::SpriteLayer;

use super::countdown_order;
use crate::figures::COUNTDOWN_COLOURS;

#[test]
fn the_countdown_replaces_each_colour_row_with_row_5() {
    assert_eq!(COUNTDOWN_COLOURS.number(), 5);
    assert_eq!(COUNTDOWN_COLOURS.row().get(), 5);
}

#[test]
fn the_countdown_group_orders_only_its_own_layer() {
    assert_eq!(countdown_order().layers(), [SpriteLayer::Countdown]);
}
