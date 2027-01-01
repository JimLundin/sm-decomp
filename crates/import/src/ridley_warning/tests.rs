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
    let (end, rows) = art.english.cells().steps().split_last().unwrap();
    assert!(*end == Step::End, "the English cells do not end");
    assert_eq!(rows.len(), 58);
    let mut printed = 0;
    for (index, row) in rows.iter().enumerate() {
        let Timed { shows, hold } = shown(row).expect("expected a timed cell");
        assert_eq!(hold.get(), if index == 0 { 1 } else { 3 });
        if let WarningEnglishCell::Letter { stroke, .. } = shows {
            printed += 1;
            assert_eq!(stroke, stroke_after(printed));
        }
    }
    assert_eq!(printed, 54);
    assert_eq!(art.english.terminal_rest().get(), 2);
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

const fn stroke_after(printed: usize) -> WarningStroke {
    if printed.is_multiple_of(2) {
        WarningStroke::Offered
    } else {
        WarningStroke::Silent
    }
}

type EnglishFrame = Step<types::program::clip::Clip<WarningEnglishCell>>;

#[derive(Debug, PartialEq, Eq)]
enum EnglishStep {
    Letter(WarningStroke),
    Blank,
    End,
    Other,
}

struct Timed {
    shows: WarningEnglishCell,
    hold: types::program::Frames,
}

const fn shown(step: &EnglishFrame) -> Option<Timed> {
    match step {
        Step::Show { shows, hold } => Some(Timed {
            shows: *shows,
            hold: *hold,
        }),
        Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::Family(_)
        | Step::End => None,
    }
}

const fn english_step(step: &EnglishFrame) -> EnglishStep {
    match step {
        Step::Show {
            shows: WarningEnglishCell::Letter { stroke, .. },
            ..
        } => EnglishStep::Letter(*stroke),
        Step::Show {
            shows: WarningEnglishCell::Blank(_),
            ..
        } => EnglishStep::Blank,
        Step::End => EnglishStep::End,
        Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::Family(_) => EnglishStep::Other,
    }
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
    use WarningStroke::{Offered, Silent};
    let read = Reader::new(Lorom::new(&[]), "warning pace");
    let glyph = english_glyph(read, b'A').unwrap();
    let letters = Vec::from_iter(
        [glyph, None, glyph]
            .into_iter()
            .enumerate()
            .map(|(column, symbol)| first_row_letter(column, symbol)),
    );
    let english = program(read, letters.clone(), 4).unwrap();
    let steps = english.cells().steps();
    assert_eq!(
        Vec::from_iter(steps.iter().map(english_step)),
        [
            EnglishStep::Letter(Silent),
            EnglishStep::Blank,
            EnglishStep::Letter(Offered),
            EnglishStep::End,
        ],
        "expected a silent letter, a pause and an audible letter"
    );
    let holds = Vec::from_iter(steps.iter().filter_map(shown).map(|timed| timed.hold.get()));
    assert_eq!(holds.get(1..), Some([5, 5].as_slice()));
    assert_eq!(english.terminal_rest().get(), 4);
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

#[test]
fn warning_import_requires_timed_cells_inside_the_plane() {
    let read = Reader::new(Lorom::new(&[]), "invented warning");
    for letters in [Vec::new(), Vec::from([first_row_letter(32, None)])] {
        assert_eq!(program(read, letters, 0), Err(read.refused(Why::Layout)));
    }
    let admitted = program(read, Vec::from([first_row_letter(31, None)]), 0).unwrap();
    let wire = canonical::try_to_bytes(&admitted).unwrap();
    assert_eq!(canonical::from_bytes(&wire), Ok(admitted));
}

#[derive(serde::Serialize)]
struct WarningRows {
    cells: types::program::Program<types::program::clip::Clip<WarningEnglishCell>>,
    terminal_rest: actors::warning::text::WarningTerminalRest,
}

#[test]
fn warning_bytes_must_describe_a_timed_program() {
    use actors::warning::text::{WarningEnglishProgram, WarningTerminalRest};
    use types::program::{Frames, Program, clip};
    let show = |x| {
        clip::show(
            WarningEnglishCell::Blank(types::Pair { x, y: 1 }),
            Frames::ONE,
        )
    };
    for steps in [
        Vec::from([Step::End]),
        Vec::from([show(0)]),
        Vec::from([show(32), Step::End]),
        Vec::from([show(1), Step::End, Step::End]),
    ] {
        let rows = WarningRows {
            cells: Program(steps),
            terminal_rest: WarningTerminalRest::new(0).unwrap(),
        };
        let bytes = canonical::try_to_bytes(&rows).unwrap();
        assert_eq!(
            canonical::from_bytes::<WarningEnglishProgram>(&bytes),
            Err(canonical::DecodeError::Refused)
        );
    }
}
