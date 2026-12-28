use super::{
    BANK, Frames, Lorom, PUFF_FIGURES, Place, Reader, Rules, VentFacing, Why, picture_start,
    visible,
};
use crate::rom::{Rom, write_test_words};

#[test]
fn a_visible_vent_row_cannot_select_another_facings_art() {
    let mut image = vec![0; Rom::SIZE];
    let start = 0xf04d;
    let at = Place::new(BANK, start);
    let figure = picture_start(VentFacing::Up);
    let mut words = Vec::from([
        0xf11d,
        1,
        figure,
        0xf127,
        start,
        start + 0x14,
        0xf11d,
        u16::from(Rules::default().steam_rest.get()),
        figure,
        0xf135,
    ]);
    for _ in 0..PUFF_FIGURES {
        words.extend([17, figure]);
    }
    words.extend([0x80ed, start + 0xc]);
    write_test_words(&mut image, at, &words);
    let read = Reader::new(Lorom::new(&image), "test steam");
    let shows = visible(read, start, VentFacing::Up).unwrap();
    assert_eq!(shows[0].hold, Frames::of::<17>());

    write_test_words(
        &mut image,
        at.advance(0x16).unwrap(),
        &[picture_start(VentFacing::Left)],
    );
    let steam_reader = Reader::new(Lorom::new(&image), "test steam");
    assert_eq!(
        visible(steam_reader, start, VentFacing::Up)
            .unwrap_err()
            .why,
        Why::Unknown
    );
}
