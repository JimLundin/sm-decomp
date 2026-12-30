use super::{
    BANK, Cell, FOREGROUND_BASE, FOREGROUND_TILES, Letter, Lorom, Place, Reader, Refused,
    RomAddress, SPRITE_LIST, SheetWindow, Step, TileRef, WarningEnglishCell, WarningStroke, Why,
    english_glyph, import, patch, program,
};

#[test]
fn patch_checks_alignment_capacity_and_complete_tiles() {
    let bytes = [0; 32];
    let read = Reader::new(Lorom::new(&bytes), "test patch");
    assert_eq!(
        patch(read, 0x1820, &bytes, FOREGROUND_TILES).unwrap().first,
        TileRef(898)
    );
    assert_eq!(
        patch(read, 0x1821, &bytes, FOREGROUND_TILES),
        Err(read.refused(Why::Layout))
    );
    assert_eq!(
        patch(
            read,
            0x1820,
            bytes.get(..31).expect("a short patch"),
            FOREGROUND_TILES
        ),
        Err(read.refused(Why::Layout))
    );
    assert_eq!(
        patch(
            read,
            0x1820,
            &bytes,
            SheetWindow {
                base: FOREGROUND_BASE,
                capacity: 898
            }
        ),
        Err(read.refused(Why::Layout))
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn checked_warning_imports_from_the_cartridge() {
    let rom = crate::rom::test_image();
    let art = import(Lorom::new(&rom)).unwrap();
    assert_eq!(
        art.sprites
            .iter()
            .map(|batch| batch.tiles.0.len())
            .sum::<usize>(),
        97
    );
    assert_eq!(art.foreground.len(), 8);
    let (end, rows) = art.english.cells.steps().split_last().unwrap();
    assert!(*end == Step::End, "the English cells do not end");
    assert_eq!(rows.len(), 58);
    let mut printed = 0;
    for (index, row) in rows.iter().enumerate() {
        let Step::Show { shows, hold } = row else {
            panic!("expected a timed cell")
        };
        assert_eq!(hold.get(), if index == 0 { 1 } else { 3 });
        if let WarningEnglishCell::Letter { stroke, .. } = shows {
            printed += 1;
            assert_eq!(
                *stroke,
                if printed % 2 == 0 {
                    WarningStroke::Offered
                } else {
                    WarningStroke::Silent
                }
            );
        }
    }
    assert_eq!(printed, 54);
    assert_eq!(art.english.terminal_rest.get(), 2);
    assert_eq!(art.subtitle.start().hold.get(), 32);

    let dest = crate::rom::test_offset(RomAddress::new(BANK, SPRITE_LIST.wrapping_add(5)));
    let flipped = rom.get(dest).unwrap() ^ 1;
    let malformed =
        crate::rom::patched_image(&rom, &[crate::rom::TestPatch::bytes(dest, &[flipped])]);
    assert_eq!(
        import(Lorom::new(&malformed)).err(),
        Some(Refused::new("Ceres warning sprite transfers", Why::Layout))
    );
}

fn first_row_letter(column: usize, glyph: Option<Cell>) -> Letter {
    Letter {
        glyph,
        place: Place {
            row: 1,
            column: u8::try_from(column).unwrap(),
        },
    }
}

#[test]
fn blanks_keep_their_hold_and_leave_the_next_stroke_armed() {
    let read = Reader::new(Lorom::new(&[]), "warning pace");
    let glyph = english_glyph(read, b'A').unwrap();
    let letters = Vec::from_iter(
        [glyph, None, glyph]
            .into_iter()
            .enumerate()
            .map(|(column, symbol)| first_row_letter(column, symbol)),
    );
    let english = program(read, letters.clone(), 4).unwrap();
    let [
        Step::Show {
            shows:
                WarningEnglishCell::Letter {
                    stroke: WarningStroke::Silent,
                    ..
                },
            ..
        },
        Step::Show {
            shows: WarningEnglishCell::Blank(_),
            hold: space,
        },
        Step::Show {
            shows:
                WarningEnglishCell::Letter {
                    stroke: WarningStroke::Offered,
                    ..
                },
            hold: letter,
        },
        Step::End,
    ] = english.cells.steps()
    else {
        panic!("expected a silent letter, a pause and an audible letter")
    };
    assert_eq!(
        (space.get(), letter.get(), english.terminal_rest.get()),
        (5, 5, 4)
    );
    check_unpaced(read, letters);
}

fn check_unpaced(read: Reader<'_>, letters: Vec<Letter>) {
    assert_eq!(
        program(read, letters, u16::MAX).err(),
        Some(crate::reader::Refused {
            record: "warning pace".to_owned(),
            why: Why::Range,
        })
    );
}
