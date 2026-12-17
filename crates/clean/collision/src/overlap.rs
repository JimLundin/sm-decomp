use types::{Hitbox, Px, part_below};

const fn distance(a: Px, b: Px) -> u16 {
    a.0.wrapping_sub(b.0).cast_signed().unsigned_abs()
}

const fn axis_overlap(a: Px, b: Px, a_radius: Px, b_radius: Px) -> bool {
    let (sum, overflowed) = a_radius.0.overflowing_add(b_radius.0);
    overflowed || distance(a, b) < sum
}

#[must_use]
pub const fn radii_overlap(a: Hitbox, b: Hitbox) -> bool {
    axis_overlap(a.centre.x, b.centre.x, a.radius.x, b.radius.x)
        && axis_overlap(a.centre.y, b.centre.y, a.radius.y, b.radius.y)
}

const fn wrapped_axis_overlap(a: Px, b: Px, a_radius: Px, b_radius: Px) -> bool {
    distance(a, b) < a_radius.0.wrapping_add(b_radius.0)
}

#[must_use]
pub const fn wrapped_radii_overlap(a: Hitbox, b: Hitbox) -> bool {
    wrapped_axis_overlap(a.centre.x, b.centre.x, a.radius.x, b.radius.x)
        && wrapped_axis_overlap(a.centre.y, b.centre.y, a.radius.y, b.radius.y)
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
    let (centre, radius) = (body.centre, body.radius);
    part_below(edges.left.0, (centre.x + radius.x).0)
        && !part_below(edges.right.0, (centre.x - radius.x).0)
        && part_below(edges.top.0, (centre.y + radius.y).0)
        && !part_below(edges.bottom.0, (centre.y - radius.y).0)
}
