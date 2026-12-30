use super::{
    BANK, Lorom, PUFF_FIGURES, Reader, RomAddress, Rules, VentFacing, Why, picture_start, visible,
};
use crate::rom::{Rom, TestPatch, blank_image, patched_image};
use types::program::Frames;

#[test]
fn a_visible_vent_row_cannot_select_another_facings_art() {
    let start = 0xf04d;
    let at = RomAddress::new(BANK, start);
    let figure = picture_start(VentFacing::Up);
    let words: Vec<u16> = [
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
    ]
    .into_iter()
    .chain(std::iter::repeat_n([17, figure], PUFF_FIGURES).flatten())
    .chain([0x80ed, start + 0xc])
    .collect();
    let image = blank_image(Rom::SIZE, &[TestPatch::words(at, &words)]);
    let read = Reader::new(Lorom::new(&image), "test steam");
    let shows = visible(read, start, VentFacing::Up).unwrap();
    assert_eq!(shows[0].hold, Frames::of::<17>());

    let other_facing = patched_image(
        &image,
        &[TestPatch::words(
            at.advance(0x16).unwrap(),
            &[picture_start(VentFacing::Left)],
        )],
    );
    let steam_reader = Reader::new(Lorom::new(&other_facing), "test steam");
    assert_eq!(
        visible(steam_reader, start, VentFacing::Up)
            .unwrap_err()
            .why,
        Why::Unknown
    );
}
