use super::{Check, SAVE_FILE_WORDS, SAVE_RAM_BYTES, SaveRam, UNUSED_WORDS};

fn image() -> [u8; SAVE_RAM_BYTES] {
    let mut bytes = [0; SAVE_RAM_BYTES];
    bytes.iter_mut().zip(0_u32..).for_each(|(byte, index)| {
        *byte = (index.wrapping_mul(7) ^ (index >> 8)).to_le_bytes()[0];
    });
    bytes
}

#[test]
fn the_image_round_trips() {
    let bytes = image();
    assert_eq!(SaveRam::from_bytes(&bytes).to_bytes(), bytes);
}

#[test]
fn the_layout_is_checks_files_unused_mirror() {
    assert_eq!(UNUSED_WORDS, 1638);
    let mut bytes = [0; SAVE_RAM_BYTES];
    // The sums column's first word, the complements column's (four words on), the first
    // file's first word (eight words on) and the second file's.
    bytes[0] = 1;
    bytes[8] = 2;
    bytes[16] = 3;
    bytes[16 + 2 * SAVE_FILE_WORDS] = 4;
    bytes[SAVE_RAM_BYTES - 16] = 5;
    bytes[SAVE_RAM_BYTES - 2] = 6;
    let ram = SaveRam::from_bytes(&bytes);
    assert_eq!(
        ram.checks.files[0],
        Check {
            sum: 1,
            complement: 2
        }
    );
    assert_eq!(ram.files[0].0[0], 3);
    assert_eq!(ram.files[1].0[0], 4);
    assert_eq!(ram.mirror.files[0].sum, 5);
    assert_eq!(ram.mirror.spare.complement, 6);
}
