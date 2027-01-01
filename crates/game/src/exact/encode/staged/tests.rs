use super::DoubleBuffer;
use rooms::doors::PassagePublication::{Held, Publishes};

#[test]
fn the_last_held_change_survives_restore_until_publication_without_a_new_draw() {
    let mut buffer = DoubleBuffer::default();
    buffer.install(Some(Vec::from([11_u8, 12])), Publishes);
    buffer.install(Some(Vec::from([21])), Held);
    buffer.install(Some(Vec::from([31])), Held);
    let bytes = canonical::try_to_bytes(&buffer).unwrap();
    let mut resumed: DoubleBuffer<Vec<u8>> = canonical::from_bytes(&bytes).unwrap();
    resumed.install(None, Held);
    assert_eq!(resumed.prepared, [31]);
    assert_eq!(resumed.published, [11, 12]);
    resumed.install(None, Publishes);
    assert_eq!(resumed.published, [31]);
    resumed.install(Some(Vec::new()), Held);
    assert_eq!(resumed.published, [31]);
    resumed.install(None, Publishes);
    assert_eq!(resumed.published, Vec::<u8>::new());
}
