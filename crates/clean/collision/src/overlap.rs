use core::num::Wrapping;

use types::bounded::{Carry, add_words};
use types::{Hitbox, Px, is_pixel_below, pixel_distance};

const fn has_axis_overlap(a: Px, b: Px, Wrapping(a_radius): Px, Wrapping(b_radius): Px) -> bool {
    let radii = add_words(a_radius, b_radius);
    matches!(radii.carry, Carry::Set) || pixel_distance(a, b) < radii.value.get()
}

#[must_use]
pub const fn has_radii_overlap(a: Hitbox, b: Hitbox) -> bool {
    has_axis_overlap(a.centre.x, b.centre.x, a.radius.x, b.radius.x)
        && has_axis_overlap(a.centre.y, b.centre.y, a.radius.y, b.radius.y)
}

const fn has_wrapped_overlap(a: Px, b: Px, Wrapping(a_radius): Px, Wrapping(b_radius): Px) -> bool {
    pixel_distance(a, b) < add_words(a_radius, b_radius).value.get()
}

#[must_use]
pub const fn is_wrapped_overlap(a: Hitbox, b: Hitbox) -> bool {
    has_wrapped_overlap(a.centre.x, b.centre.x, a.radius.x, b.radius.x)
        && has_wrapped_overlap(a.centre.y, b.centre.y, a.radius.y, b.radius.y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactEdges {
    pub left: Px,
    pub top: Px,
    pub right: Px,
    pub bottom: Px,
}

#[must_use]
pub fn has_edge_contact(edges: ContactEdges, body: Hitbox) -> bool {
    let Hitbox { centre, radius, .. } = body;
    is_pixel_below(edges.left, centre.x + radius.x)
        && !is_pixel_below(edges.right, centre.x - radius.x)
        && is_pixel_below(edges.top, centre.y + radius.y)
        && !is_pixel_below(edges.bottom, centre.y - radius.y)
}
