use render::light::{Level, ScreenLight};

fn mirror(value: u8) -> Vec<u8> {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x100));
    wram[0x51] = value;
    wram
}

#[test]
fn the_brightness_mirror_reads_as_a_level_and_whether_the_screen_is_blanked() {
    let read = |value| super::brightness(&mirror(value)).ok();
    assert_eq!(read(0x80), Some(ScreenLight::Blank(Level::BLACK)));
    assert_eq!(read(0x0F), Some(ScreenLight::FULL));
    assert_eq!(read(0x8F), Some(ScreenLight::Blank(Level::FULL)));
    assert_eq!(
        read(0x1F),
        Some(ScreenLight::FULL),
        "the bits between drive nothing"
    );
}

#[test]
fn the_brightness_observation_keeps_the_text_the_baseline_digests_hold() {
    assert_eq!(
        super::brightness_text(ScreenLight::Blank(Level::BLACK)),
        "Brightness { level: Level(0), blanking: Blanked }"
    );
    assert_eq!(
        super::brightness_text(ScreenLight::FULL),
        "Brightness { level: Level(15), blanking: Shown }"
    );
}
