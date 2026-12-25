use super::{Windows, is_masked};

#[test]
fn an_inverted_or_combined_window_only_masks_its_selected_pixels() {
    let windows = Windows {
        edges: [7, 18, 13, 21],
        ..Windows::default()
    };
    let masked = |select, logic| {
        (0..=30)
            .filter(|&x| is_masked(windows, x, select, logic))
            .collect::<Vec<u8>>()
    };
    assert_eq!(masked(2, 0), (7..=18).collect::<Vec<_>>());
    assert_eq!(masked(3, 0), (0..7).chain(19..=30).collect::<Vec<_>>());
    assert_eq!(masked(10, 0), (7..=21).collect::<Vec<_>>());
    assert_eq!(masked(10, 1), (13..=18).collect::<Vec<_>>());
    assert_eq!(masked(10, 2), (7..13).chain(19..=21).collect::<Vec<_>>());
    assert_eq!(
        masked(10, 3),
        (0..7).chain(13..=18).chain(22..=30).collect::<Vec<_>>()
    );
}
