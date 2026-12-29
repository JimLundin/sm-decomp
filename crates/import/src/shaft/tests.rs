use super::{
    DOOR_BANK, Depth, Lorom, OVERLAY, OVERLAY_FIGURES, OVERLAY_LIST, OVERLAY_TILES, PAD_ART_BANK,
    PAD_BANK, PAD_FIGURES, PAD_LIST, PLATFORM, PlatformTile, ROTATION, Refused, RomAddress,
    RotationSample, Why, import, overlay_program, pad_program, vent,
};
use crate::rom::{Rom, TestPatch, blank_image, test_offset};
use types::program::{Frames, Step};

fn overlay_piece_count(
    super::OverlayFigure { offset, pieces, .. }: super::OverlayFigure,
) -> TestPatch {
    TestPatch::words(
        RomAddress::new(DOOR_BANK, offset),
        &[u16::try_from(pieces).unwrap()],
    )
}

fn station_image() -> Vec<u8> {
    let overlay_at = test_offset(OVERLAY);
    let patches: Vec<TestPatch> = [
        TestPatch::words(ROTATION, &[258, 0xfffe, 256]),
        TestPatch::bytes(test_offset(PLATFORM), &[1, 2, 3, 4, 8, 7, 6, 5]),
        TestPatch::bytes(overlay_at, &[0x42]),
    ]
    .into_iter()
    .chain(OVERLAY_FIGURES.map(overlay_piece_count))
    .collect();
    blank_image(
        overlay_at.saturating_add(OVERLAY_TILES.saturating_mul(Depth::Four.tile_bytes())),
        &patches,
    )
}

#[test]
fn station_assets_preserve_order_and_signed_coefficients() {
    let image = station_image();
    let shaft = import(Lorom::new(&image)).unwrap();
    assert_eq!(
        shaft.rotation[0],
        RotationSample {
            hold: 258,
            cross: -2,
            diagonal: 256
        }
    );
    assert_eq!(
        shaft.platform,
        [[1, 2, 3, 4], [8, 7, 6, 5]].map(|row| row.map(PlatformTile))
    );
    assert_eq!(
        shaft.overlay.0.first().expect("an overlay tile").0[0],
        [0, 1, 0, 0, 0, 0, 1, 0]
    );
    assert_eq!(
        import(Lorom::new(image.split_last().unwrap().1)),
        Err(Refused::new(
            "shaft overlay strip",
            crate::reader::Why::Outside
        ))
    );
}

#[test]
#[ignore = "player ROM"]
fn the_placed_vent_and_all_four_puff_directions_use_separate_contact_families() {
    let rom = crate::rom::required_rom();
    let figures = vent::figures(rom.lorom()).unwrap();
    assert_eq!(figures.placed.pieces().len(), 0);
    assert_eq!(figures.placed.contact_boxes().len(), 1);
    assert_eq!(
        figures
            .placed
            .contact_boxes()
            .first()
            .map(|&contact| <[i16; 4]>::from(contact)),
        Some([0; 4])
    );
    assert_ne!(
        figures.placed_reactions.unwrap().touch,
        figures.puff_reactions.unwrap().touch
    );
    for (_, direction) in &figures.puffs {
        assert_eq!(direction.len(), 7);
        assert_eq!(
            direction.each_ref().map(|art| art.contact_boxes().len()),
            [1, 1, 1, 1, 1, 0, 0]
        );
    }
}

#[test]
fn the_overlay_program_imports_the_alternate_figure_and_checks_the_loop() {
    let at = RomAddress::new(DOOR_BANK, OVERLAY_LIST);
    let show = at.advance(2).unwrap();
    let [
        _,
        super::OverlayFigure {
            id: alternate,
            offset: alternate_map,
            ..
        },
    ] = OVERLAY_FIGURES;
    let words = |loop_target| [0xf68b, 7, alternate_map, 0x80ed, loop_target];
    let image = blank_image(Rom::SIZE, &[TestPatch::words(at, &words(show.offset))]);
    let program = overlay_program(Lorom::new(&image)).unwrap();
    assert_eq!(
        program.rows().0.first(),
        Some(&Step::Show {
            shows: alternate,
            hold: Frames::of::<7>()
        })
    );

    let looped = blank_image(
        Rom::SIZE,
        &[TestPatch::words(
            at,
            &words(show.advance(2).unwrap().offset),
        )],
    );
    assert_eq!(
        overlay_program(Lorom::new(&looped)).unwrap_err().why,
        Why::Layout
    );
}

#[test]
fn the_pad_rows_accept_authored_holds_and_reject_a_control_as_a_hold() {
    let [
        super::PadFigure {
            look: first,
            offset: first_map,
        },
        super::PadFigure {
            offset: second_map, ..
        },
    ] = PAD_FIGURES;
    let at = RomAddress::new(PAD_BANK, PAD_LIST);
    let image = |alternate_hold| {
        blank_image(
            Rom::SIZE,
            &[
                TestPatch::words(RomAddress::new(PAD_ART_BANK, first_map), &[4]),
                TestPatch::words(RomAddress::new(PAD_ART_BANK, second_map), &[4]),
                TestPatch::words(
                    at,
                    &[11, first_map, alternate_hold, first_map, 0x81ab, PAD_LIST],
                ),
            ],
        )
    };
    let authored = image(13);
    let program = pad_program(Lorom::new(&authored)).unwrap();
    assert_eq!(
        program.rows().0.get(1),
        Some(&Step::Show {
            shows: first,
            hold: Frames::of::<13>()
        })
    );

    let control = image(0x8000);
    assert_eq!(
        pad_program(Lorom::new(&control)).unwrap_err().why,
        Why::Range
    );
}
