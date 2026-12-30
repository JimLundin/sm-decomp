use render::ColourOwner;
use render::sprite::SpriteLayer;

use super::countdown_order;
use crate::figures::COUNTDOWN_OWNER;

#[test]
fn the_countdown_uses_the_common_colour_owner() {
    assert_eq!(COUNTDOWN_OWNER, ColourOwner::Common);
}

#[test]
fn the_countdown_group_orders_only_its_own_layer() {
    assert_eq!(countdown_order().layers(), [SpriteLayer::Countdown]);
}
