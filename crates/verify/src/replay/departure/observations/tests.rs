use super::{PendingWrite, pending_write};

#[test]
fn the_pending_byte_needs_a_unique_visible_write_frontier() {
    let prior = [0, 0, 0, 0];
    let received = [1, 2, 0, 0];
    assert_eq!(
        pending_write(&prior, &received, &[1, 2, 3, 4]),
        Some(PendingWrite {
            offset: 2,
            value: 3
        })
    );
    assert_eq!(pending_write(&prior, &received, &[1, 2, 0, 4]), None);
}
