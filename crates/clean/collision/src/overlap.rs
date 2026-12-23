use types::{Hitbox, Px, is_pixel_below, pixel_distance};

const fn has_axis_overlap(a: Px, b: Px, a_radius: Px, b_radius: Px) -> bool {
    let (sum, overflowed) = a_radius.0.overflowing_add(b_radius.0);
    overflowed || pixel_distance(a, b) < sum
}

#[must_use]
pub const fn radii_overlap(a: Hitbox, b: Hitbox) -> bool {
    has_axis_overlap(a.centre.x, b.centre.x, a.radius.x, b.radius.x)
        && has_axis_overlap(a.centre.y, b.centre.y, a.radius.y, b.radius.y)
}

const fn has_wrapped_overlap(a: Px, b: Px, a_radius: Px, b_radius: Px) -> bool {
    pixel_distance(a, b) < a_radius.0.wrapping_add(b_radius.0)
}

#[must_use]
pub const fn wrapped_radii_overlap(a: Hitbox, b: Hitbox) -> bool {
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
pub fn edges_touch(edges: ContactEdges, body: Hitbox) -> bool {
    let Hitbox { centre, radius, .. } = body;
    is_pixel_below(edges.left, centre.x + radius.x)
        && !is_pixel_below(edges.right, centre.x - radius.x)
        && is_pixel_below(edges.top, centre.y + radius.y)
        && !is_pixel_below(edges.bottom, centre.y - radius.y)
}
