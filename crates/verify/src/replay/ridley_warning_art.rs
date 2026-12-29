use crate::cache::Cache;
use actors::warning::text::WarningEnglishCell;
use data::assets::art::{BackgroundPriority, Cell, PaletteRow};
use data::assets::ridley_warning::{Art, SheetPatch};
use data::assets::ridley_warning::{Letter, Place};
use game::exact::encode::tiles;
use import::rom::Rom;
use oracle_record::FrameRecord;

const ART_BEGIN: u64 = 1270;
const HEADING: u64 = 1284;
const TYPING_DONE: u64 = 1584;

fn cut(cache: &mut Cache, number: u64) -> FrameRecord {
    super::readers::record(cache, number).unwrap()
}

fn check_batch(
    drawing: &mut [u16],
    cache: &mut Cache,
    (row, number): (&str, u64),
    patch: &SheetPatch,
) {
    let before = cut(cache, number.wrapping_sub(1));
    let after = cut(cache, number);
    let span = tiles::warning_sheet(drawing, patch).unwrap();
    let held = before.vram.get(span.clone()).expect("held sheet span");
    let expected = drawing.get(span.clone()).expect("drawn sheet span");
    assert!(held.ne(expected), "{row} {number} held art");
    assert!(
        after.vram.get(span) == Some(expected),
        "{row} {number} transferred art"
    );
}

fn warning_place(position: types::Pair<u16>) -> Place {
    Place {
        column: u8::try_from(position.x).unwrap(),
        row: u8::try_from(position.y).unwrap(),
    }
}

fn check_text(drawing: &mut [u16], cache: &mut Cache, row: &str, art: &Art) {
    let heading = cut(cache, HEADING);
    let done = cut(cache, TYPING_DONE);
    let span = tiles::warning_line(drawing, &art.heading).unwrap();
    let drawn_heading = heading.vram.get(span.clone()).expect("heading span");
    let expected = drawing.get(span.clone()).expect("drawn heading span");
    assert!(drawn_heading == expected, "{row} heading cells");
    assert!(
        done.vram.get(span) == Some(expected),
        "{row} carried heading cells"
    );
    for (index, step) in art.english.cells.steps().iter().enumerate() {
        if let Some(letter) = english_letter(step) {
            check_letter(
                drawing,
                &done,
                letter,
                &format!("{row} English slot {index}"),
            );
        }
    }
}

fn english_letter(
    step: &types::program::Step<types::program::clip::Clip<WarningEnglishCell>>,
) -> Option<Letter> {
    use types::program::Step;
    match step {
        Step::Show { shows, .. } => Some(shown_letter(shows)),
        Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::Family(_)
        | Step::End => None,
    }
}

fn shown_letter(shows: &WarningEnglishCell) -> Letter {
    match shows {
        WarningEnglishCell::Letter { glyph, .. } => {
            let cell = Cell::from_look(glyph.glyph, PaletteRow(5), BackgroundPriority::Front);
            Letter {
                place: warning_place(glyph.cell),
                glyph: Some(cell),
            }
        }
        &WarningEnglishCell::Blank(cell) => Letter {
            place: warning_place(cell),
            glyph: None,
        },
    }
}

fn check_letter(drawing: &mut [u16], done: &FrameRecord, letter: Letter, label: &str) {
    let letter_span = tiles::warning_letter(drawing, &letter).unwrap();
    assert!(
        done.vram.get(letter_span.clone())
            == Some(drawing.get(letter_span).expect("drawn letter span")),
        "{label}"
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn imported_warning_art_matches_native_transfers() {
    let sources = super::played::tests::sources();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let art = &crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .warning;
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        let mut cache = super::row_cache(&sources, row, TYPING_DONE).unwrap();
        let mut drawing = cut(&mut cache, ART_BEGIN).vram;
        for (number, batch) in ((ART_BEGIN + 1)..).zip(&art.sprites) {
            check_batch(&mut drawing, &mut cache, (row, number), batch);
        }
        for (number, batch) in ((HEADING - 7)..).zip(&art.foreground) {
            check_batch(&mut drawing, &mut cache, (row, number), &batch.patch);
        }
        check_text(&mut drawing, &mut cache, row, art);
    }
}
