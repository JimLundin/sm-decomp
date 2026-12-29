#![cfg(test)]

use super::{Outcome, Video, WALL_COLOURS, colours};
use crate::replay::compared;
use crate::replay::played::ReplayStop;
use crate::replay::played::colours::visible::Sample;
use crate::replay::played::ridley::flipped_colour;
use crate::replay::played::{rows::Playback, seed_controller, tests::RoomFixture};
use game::state::video::{BgMode, Registers, VideoMemory};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_stopped_retreat_compares_the_visible_wall_colours() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("samus-ceres-push", 1156)?;
    let controller = seed_controller(&seed)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1157..=1157))?,
        ReplayStop::expected_end(1)
    );
    let record = rows.record(1157)?;
    let live = &run.view()?.video.video;
    let check = |video: &Video| {
        let (mut expected, mut actual) = (Vec::new(), Vec::new());
        colours(&record, video, (&mut expected, &mut actual))?;
        compared(record.index, &expected, &actual)
    };
    check(live)?;

    let shown = crate::replay::played::colours::visible::shown(&record)?;
    let slot = WALL_COLOURS
        .iter()
        .flat_map(
            |super::WallColourStrip {
                 palette_slots: range,
                 ..
             }| range.clone(),
        )
        .find(|&slot| shown.get(slot) == Some(&Sample::Unused))
        .unwrap();
    let spare = Video {
        memory: VideoMemory {
            cgram: flipped_colour(&live.memory.cgram, slot),
            ..live.memory.clone()
        },
        ..live.as_ref().clone()
    };
    check(&spare)?;

    let super::WallColourStrip {
        diagnostic_name: field,
        palette_slots: mut slots,
    } = WALL_COLOURS
        .into_iter()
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
    let fetched = slots
        .find(|&index| shown.get(index) == Some(&Sample::Fetched))
        .unwrap();
    let visible = Video {
        memory: VideoMemory {
            cgram: flipped_colour(&live.memory.cgram, fetched),
            ..live.memory.clone()
        },
        ..live.as_ref().clone()
    };
    assert_eq!(
        check(&visible),
        Err(Outcome::Difference {
            cut: 1157,
            field: field.into(),
        }),
    );

    let committed = live.committed;
    let premature = Video {
        committed: Registers {
            mode: BgMode::AFFINE,
            ..committed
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
