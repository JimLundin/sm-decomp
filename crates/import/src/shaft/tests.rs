use super::{
    DOOR_BANK, Depth, Lorom, OVERLAY, OVERLAY_FIGURES, OVERLAY_LIST, OVERLAY_TILES, PAD_ART_BANK,
    PAD_BANK, PAD_FIGURES, PAD_LIST, PLATFORM, PlatformTile, ROTATION, Refused, RomAddress,
    RotationSample, Why, import, overlay_program, pad_program, vent,
};
use crate::rom::{Rom, write_test_bytes, write_test_words};
use types::program::{Frames, Step};

#[test]
fn station_assets_preserve_order_and_signed_coefficients() {
    let mut image = vec![0; crate::rom::Rom::SIZE];
    let empty = Lorom::new(&image);
    let overlay_at = empty.file_offset(OVERLAY).unwrap();
    let platform_at = empty.file_offset(PLATFORM).unwrap();
    image.truncate(overlay_at + OVERLAY_TILES * Depth::Four.tile_bytes());
    write_test_words(&mut image, ROTATION, &[258, 0xfffe, 256]);
    write_test_bytes(&mut image, platform_at, &[1, 2, 3, 4, 8, 7, 6, 5]);
    write_test_bytes(&mut image, overlay_at, &[0x42]);
    for super::OverlayFigure { offset, pieces, .. } in OVERLAY_FIGURES {
        write_test_words(
            &mut image,
            RomAddress::new(DOOR_BANK, offset),
            &[u16::try_from(pieces).unwrap()],
        );
    }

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
    assert_eq!(shaft.overlay.0[0].0[0], [0, 1, 0, 0, 0, 0, 1, 0]);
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
    let mut image = vec![0; Rom::SIZE];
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
    write_test_words(&mut image, at, &words(show.offset));
    let program = overlay_program(Lorom::new(&image)).unwrap();
    assert_eq!(
        program.rows().0.first(),
        Some(&Step::Show {
            shows: alternate,
            hold: Frames::of::<7>()
        })
    );

    write_test_words(&mut image, at, &words(show.advance(2).unwrap().offset));
    assert_eq!(
        overlay_program(Lorom::new(&image)).unwrap_err().why,
        Why::Layout
    );
}

#[test]
fn the_pad_rows_accept_authored_holds_and_reject_a_control_as_a_hold() {
    let mut image = vec![0; Rom::SIZE];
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
    for offset in [first_map, second_map] {
        write_test_words(&mut image, RomAddress::new(PAD_ART_BANK, offset), &[4]);
    }
    let words = |alternate_hold| [11, first_map, alternate_hold, first_map, 0x81ab, PAD_LIST];
    write_test_words(&mut image, at, &words(13));
    let program = pad_program(Lorom::new(&image)).unwrap();
    assert!(matches!(
        program.rows().0.get(1),
        Some(Step::Show { shows, hold }) if *shows == first && *hold == Frames::of::<13>()
    ));

    write_test_words(&mut image, at, &words(0x8000));
    assert_eq!(pad_program(Lorom::new(&image)).unwrap_err().why, Why::Range);
}
