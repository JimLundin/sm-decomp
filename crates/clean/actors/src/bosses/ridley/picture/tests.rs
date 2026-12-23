use super::{Pair, part_origin};

#[test]
fn part_origin_uses_carry_for_visibility_only() {
    let origin = part_origin(Pair { x: -128, y: 0 }, Pair { x: -1, y: 383 });
    assert_eq!(origin, Some(Pair { x: -129, y: 383 }));
    assert_eq!(
        part_origin(Pair { x: 0, y: -1 }, Pair { x: 0, y: 384 }),
        None
    );
    assert_eq!(
        part_origin(Pair { x: -129, y: 0 }, Pair { x: 0, y: 0 }),
        None
    );
}
