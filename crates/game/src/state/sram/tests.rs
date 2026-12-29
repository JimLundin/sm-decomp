use super::{Check, SAVE_FILE_WORDS, SAVE_RAM_BYTES, SaveRam, UNUSED_WORDS};

fn image() -> [u8; SAVE_RAM_BYTES] {
    core::array::from_fn(image_byte)
}

fn image_byte(offset: usize) -> u8 {
    let index = u32::try_from(offset).unwrap();
    let [low, ..] = (index.wrapping_mul(7) ^ (index >> 8)).to_le_bytes();
    low
}

#[test]
fn the_image_round_trips() {
    let bytes = image();
    assert_eq!(SaveRam::from_bytes(&bytes).to_bytes(), bytes);
}

#[test]
fn the_layout_is_checks_files_unused_mirror() {
    const PRIMARY_FILE_SUM: usize = 0;
    const PRIMARY_FILE_COMPLEMENT: usize = 8;
    const FIRST_FILE_PAYLOAD: usize = 16;
    const SECOND_FILE_PAYLOAD: usize = 16 + 2 * SAVE_FILE_WORDS;
    const MIRROR_FILE_SUM: usize = SAVE_RAM_BYTES - 16;
    const MIRROR_SPARE_COMPLEMENT: usize = SAVE_RAM_BYTES - 2;

    const fn marked(offset: usize) -> u8 {
        match offset {
            PRIMARY_FILE_SUM => 1,
            PRIMARY_FILE_COMPLEMENT => 2,
            FIRST_FILE_PAYLOAD => 3,
            SECOND_FILE_PAYLOAD => 4,
            MIRROR_FILE_SUM => 5,
            MIRROR_SPARE_COMPLEMENT => 6,
            _ => 0,
        }
    }

    assert_eq!(UNUSED_WORDS, 1638);
    let bytes = core::array::from_fn(marked);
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
