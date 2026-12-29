use crate::replay::{Sources, compare::Observation, index::Index, readers::Projection};
use oracle_record::FrameRecord;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_flash_compares_exposed_obj_rgb() {
    const FIRST_FLASH: u64 = 111;
    const FIRST_USED: usize = 1;
    const UNFETCHED: usize = 14;
    let sources = crate::replay::played::tests::sources();
    let lock = crate::replay::read_lock(&sources).unwrap();
    let mut rows = crate::replay::played::open_rows(&sources, &lock, "any-intro-2219").unwrap();
    let previous = rows.record(FIRST_FLASH - 1).unwrap();
    let recorded = rows.record(FIRST_FLASH).unwrap();
    let rom = crate::replay::cartridge::open(&sources.rom).unwrap();
    let reader = super::Expectations::new(rom.lorom()).unwrap();
    let actual = played_through(&sources, FIRST_FLASH);
    let row = super::super::colours::FLASH_CGRAM;
    let unseen = FrameRecord {
        cgram: flipped(&recorded.cgram, &[row, row + UNFETCHED]),
        ..recorded.clone()
    };
    let benign = reader
        .read_record(&previous, &unseen, FIRST_FLASH)
        .unwrap()
        .observations;
    crate::replay::compared(FIRST_FLASH, &benign.fields, &actual).unwrap();

    let seen = FrameRecord {
        cgram: flipped(&recorded.cgram, &[row, row + UNFETCHED, row + FIRST_USED]),
        ..recorded
    };
    let visible = reader
        .read_record(&previous, &seen, FIRST_FLASH)
        .unwrap()
        .observations;
    assert_eq!(
        crate::replay::compared(FIRST_FLASH, &visible.fields, &actual),
        Err(crate::replay::Outcome::Difference {
            cut: FIRST_FLASH,
            field: "flashback.cgram".into(),
        })
    );
}

fn flipped(cgram: &[u16], rows: &[usize]) -> Box<[u16]> {
    cgram
        .iter()
        .enumerate()
        .map(|(at, &colour)| flipped_colour(colour, at, rows))
        .collect()
}

fn flipped_colour(colour: u16, at: usize, rows: &[usize]) -> u16 {
    if rows.contains(&at) {
        colour ^ 1
    } else {
        colour
    }
}

fn played_through(sources: &Sources, stop: u64) -> Vec<Observation> {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "flashback/zebes-encounter")
        .unwrap();
    let mut scope = super::super::admit(case, sources).unwrap();
    let mut last_outputs = None;
    for cut in scope.schedule.into_iter().take_while(|&cut| cut <= stop) {
        last_outputs = Some(scope.inputs.advance(&mut scope.production, cut).unwrap());
    }
    let outputs = last_outputs.unwrap();
    scope
        .actual
        .accept(
            &scope.inputs,
            Projection {
                production: &scope.production,
                outputs,
                cut: stop,
            },
        )
        .unwrap()
}
