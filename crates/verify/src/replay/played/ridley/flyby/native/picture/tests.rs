#![cfg(test)]

use super::{super::display, super::plane, super::published, *};
use crate::replay::compared;
use crate::replay::played::ReplayStop;
use crate::replay::played::{rows::Playback, seed_controller, tests::RoomFixture};
use game::state::video::{BgMode, Mode7, Mode7Select, Video};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flyby_compares_the_shown_plane_tiles_and_body_colours() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("samus-ceres-push", 1156)?;
    let controller = seed_controller(&seed)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1157..=1158))?,
        ReplayStop::expected_end(2)
    );
    let first = rows.record(1158)?;
    let live = &run.view()?.video.video;
    let NativePicture {
        display,
        picture,
        expected,
    } = native(&first)?;
    let check = |video: &Video| compare(&first, &picture, &expected, video);
    check(live)?;

    let mut spare = live.clone();
    let (spare_slot, _) = FLYBY_COLOURS
        .zip(picture.colours)
        .find(|&(_, shown)| shown == Sample::Unused)
        .unwrap();
    spare.memory.cgram[spare_slot].0 ^= 1;
    spare.committed.mode7.select.0 ^= 0x04;
    spare.batch.registers.mode7.matrix = [0; 4];
    check(&spare)?;

    let mut visible = live.clone();
    let (shown_slot, _) = FLYBY_COLOURS
        .zip(picture.colours)
        .find(|&(_, shown)| shown == Sample::Fetched)
        .unwrap();
    visible.memory.cgram[shown_slot].0 ^= 1;
    assert_eq!(
        check(&visible),
        Err(change(1158, "ridley.flyby.body.cgram"))
    );
    let mut changed = live.clone();
    changed.committed.mode7.centre[0] += 1;
    assert_eq!(check(&changed), Err(change(1158, "ridley.flyby.pivot")));
    let mut modified = live.clone();
    modified.batch.registers.scroll[0].y ^= 0x0400;
    assert_eq!(check(&modified), Err(change(1158, "ridley.flyby.scroll")));
    let mut adjusted = live.clone();
    adjusted.committed.mode7.select.0 = display.mode7.select.0 ^ 0x40;
    assert_eq!(check(&adjusted), Err(change(1158, "ridley.flyby.aperture")));
    let mut altered = live.clone();
    let mask = picture.cells[0];
    assert_ne!(mask, 0);
    let at = TILES[0].start + usize::try_from(mask.trailing_zeros()).unwrap();
    altered.memory.vram.as_mut_slice()[at] ^= 1;
    assert_eq!(check(&altered), Err(change(1158, "ridley.flyby.tiles.0")));

    let mut resumed = run.restore_room(1158)?;
    let initial_controller = seed_controller(&first)?;
    assert_eq!(
        resumed.through(
            &mut rows,
            Playback::new(first, initial_controller, 1159..=1270)
        )?,
        ReplayStop::expected_end(112)
    );
    let last = rows.record(1270)?;
    let NativePicture {
        picture: last_picture,
        expected: last_expected,
        ..
    } = native(&last)?;
    let mut resumed_video = resumed.view()?.video.video.clone();
    let check_last = |video: &Video| compare(&last, &last_picture, &last_expected, video);
    check_last(&resumed_video)?;
    resumed_video.committed.mode7 = Mode7 {
        matrix: [1; 4],
        centre: [2; 2],
        select: Mode7Select(resumed_video.committed.mode7.select.0 ^ 0xc3),
    };
    resumed_video.memory.vram.as_mut_slice()[at] ^= 1;
    resumed_video.memory.cgram[shown_slot].0 ^= 1;
    check_last(&resumed_video)?;

    resumed_video.committed.mode = BgMode::AFFINE;
    assert_eq!(
        check_last(&resumed_video),
        Err(change(1270, "ridley.flyby.plane"))
    );
    Ok(())
}

struct NativePicture {
    display: Registers,
    picture: Picture,
    expected: Vec<Observation>,
}

fn native(record: &FrameRecord) -> Result<NativePicture, Outcome> {
    let display = display(record)?;
    let picture = Picture::read(record, &display)?;
    let mut expected = plane(&display, affine_scroll(record)?)?;
    expected.extend(picture.tiles(&record.vram)?);
    expected.push(picture.colours(&record.cgram)?);
    Ok(NativePicture {
        display,
        picture,
        expected,
    })
}

fn compare(
    record: &FrameRecord,
    picture: &Picture,
    expected: &[Observation],
    video: &Video,
) -> Result<(), Outcome> {
    compared(record.index, expected, &published(video, picture)?)
}

fn change(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: field.into(),
    }
}
