use types::brightness::{Blanking, Brightness, Level};

fn mirror(value: u8) -> Vec<u8> {
    let mut wram = vec![0; 0x100];
    wram[0x51] = value;
    wram
}

#[test]
fn the_brightness_mirror_reads_as_a_level_and_whether_the_screen_is_blanked() {
    let read = |value| super::brightness(&mirror(value)).ok();
    assert_eq!(
        read(0x80),
        Some(Brightness {
            level: Level::BLACK,
            blanking: Blanking::Blanked
        })
    );
    assert_eq!(read(0x0F), Some(Brightness::FULLY_UP));
    assert_eq!(
        read(0x8F),
        Some(Brightness {
            level: Level::FULL,
            blanking: Blanking::Blanked
        })
    );
    assert_eq!(
        read(0x1F),
        Some(Brightness::FULLY_UP),
        "the bits between drive nothing"
    );
}
