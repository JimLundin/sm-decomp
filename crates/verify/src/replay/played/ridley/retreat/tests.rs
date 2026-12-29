#![cfg(test)]

use super::{ObservationLanes, Outcome, Video, WALL_COLOURS, colours};
use crate::replay::compared;
use crate::replay::played::colours::visible::Sample;
use crate::replay::played::tests::{RoomFixture, flipped_colour, play_span};
use game::state::video::BgMode;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_stopped_retreat_compares_the_visible_wall_colours() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("samus-ceres-push", 1156)?;
    play_span(&mut run, &mut rows, seed, 1157..=1157)?;
    let record = rows.record(1157)?;
    let live = &run.view()?.video.video;
    let check = |video: &Video| checked_colours(&record, video);
    check(live)?;

    let shown = crate::replay::played::colours::visible::shown(&record)?;
    check(&with_colour_flipped(live, unused_wall_slot(&shown)))?;
    let FetchedWall { field, slot } = fetched_wall(&shown);
    assert_eq!(
        check(&with_colour_flipped(live, slot)),
        Err(Outcome::Difference { cut: 1157, field }),
    );

    let live_committed = live.committed;
    let premature = Video {
        committed: game::state::video::Registers {
            mode: BgMode::AFFINE,
            ..live_committed
        },
        ..live.as_ref().clone()
    };
    assert_eq!(
        check(&premature),
        Err(Outcome::Difference {
            cut: 1157,
            field: "ridley.backdrop.room-view".into(),
        }),
    );
    Ok(())
}

fn checked_colours(record: &oracle_record::FrameRecord, video: &Video) -> Result<(), Outcome> {
    let mut lanes = ObservationLanes {
        expected: Vec::new(),
        actual: Vec::new(),
    };
    colours(
        record,
        video,
        ObservationLanes {
            expected: &mut lanes.expected,
            actual: &mut lanes.actual,
        },
    )?;
    compared(record.index, &lanes.expected, &lanes.actual)
}

fn unused_wall_slot(shown: &[Sample]) -> usize {
    WALL_COLOURS
        .iter()
        .flat_map(
            |super::WallColourStrip {
                 palette_slots: range,
                 ..
             }| range.clone(),
        )
        .find(|&slot| shown.get(slot) == Some(&Sample::Unused))
        .unwrap()
}

struct FetchedWall {
    field: String,
    slot: usize,
}

fn fetched_wall(shown: &[Sample]) -> FetchedWall {
    let super::WallColourStrip {
        diagnostic_name: field,
        palette_slots: slots,
    } = WALL_COLOURS
        .iter()
        .find(
            |super::WallColourStrip {
                 palette_slots: slots,
                 ..
             }| {
                slots
                    .clone()
                    .any(|index| shown.get(index) == Some(&Sample::Fetched))
            },
        )
        .unwrap();
    let slot = slots
        .clone()
        .find(|&index| shown.get(index) == Some(&Sample::Fetched))
        .unwrap();
    FetchedWall {
        field: field.to_string(),
        slot,
    }
}

fn with_colour_flipped(live: &Video, slot: usize) -> Video {
    let memory = &live.memory;
    Video {
        memory: game::state::video::VideoMemory {
            cgram: flipped_colour(&memory.cgram, slot, 1),
            ..memory.clone()
        },
        ..live.clone()
    }
}
