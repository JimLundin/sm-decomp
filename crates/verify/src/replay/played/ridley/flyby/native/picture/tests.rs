use super::{super::display, super::plane, super::published, *};
use crate::replay::compared;
use crate::replay::played::{Stop, rows::Playback, seed_controller, tests::RoomFixture};
use game::state::video::{BgMode, Video};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flyby_compares_the_shown_plane_tiles_and_body_colours() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("samus-ceres-push", 1156)?;
    let controller = seed_controller(&seed)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1157..=1158))?,
        (2, Stop::End)
    );
    let first = rows.record(1158)?;
    let live = &run.view()?.video.video;
    let (display, picture, expected) = native(&first)?;
    let check = |video: &Video| compare(&first, &picture, &expected, video);
    check(live)?;

    let mut spare = live.clone();
    let spare_slot = FLYBY_COLOURS
        .zip(picture.colours)
        .find(|&(_, shown)| shown == Sample::Unused)
        .unwrap()
        .0;
    spare.memory.cgram[spare_slot].0 ^= 1;
    spare.committed.mode7.select.0 ^= 0x04;
    spare.batch.registers.mode7.matrix = [0; 4];
    check(&spare)?;

    let mut visible = live.clone();
    let shown_slot = FLYBY_COLOURS
        .zip(picture.colours)
        .find(|&(_, shown)| shown == Sample::Fetched)
        .unwrap()
        .0;
    visible.memory.cgram[shown_slot].0 ^= 1;
    assert_eq!(
        check(&visible),
        Err(change(1158, "ridley.flyby.body.cgram"))
    );
    let mut visible = live.clone();
    visible.committed.mode7.centre[0] += 1;
    assert_eq!(check(&visible), Err(change(1158, "ridley.flyby.pivot")));
    let mut visible = live.clone();
    visible.batch.registers.scroll[0].y ^= 0x0400;
    assert_eq!(check(&visible), Err(change(1158, "ridley.flyby.scroll")));
    let mut visible = live.clone();
    visible.committed.mode7.select.0 = display.mode7.select.0 ^ 0x40;
    assert_eq!(check(&visible), Err(change(1158, "ridley.flyby.aperture")));
    let mut visible = live.clone();
    let mask = picture.cells[0];
    assert_ne!(mask, 0);
    let at = TILES[0].0 + usize::try_from(mask.trailing_zeros()).unwrap();
    visible.memory.vram.as_mut_slice()[at] ^= 1;
    assert_eq!(check(&visible), Err(change(1158, "ridley.flyby.tiles.0")));

    let mut resumed = run.restore_room(1158)?;
    let controller = seed_controller(&first)?;
    assert_eq!(
        resumed.through(&mut rows, Playback::new(first, controller, 1159..=1270))?,
        (112, Stop::End)
    );
    let last = rows.record(1270)?;
    let (_, picture, expected) = native(&last)?;
    let mut live = resumed.view()?.video.video.clone();
    let check = |video: &Video| compare(&last, &picture, &expected, video);
    check(&live)?;
    live.committed.mode7.matrix = [1; 4];
    live.committed.mode7.centre = [2; 2];
    live.committed.mode7.select.0 ^= 0xc3;
    live.memory.vram.as_mut_slice()[at] ^= 1;
    live.memory.cgram[shown_slot].0 ^= 1;
    check(&live)?;

    live.committed.mode = BgMode::AFFINE;
    assert_eq!(check(&live), Err(change(1270, "ridley.flyby.plane")));
    Ok(())
}

fn native(record: &FrameRecord) -> Result<(Registers, Picture, Vec<Observation>), Outcome> {
    let display = display(record)?;
    let picture = Picture::read(record, &display)?;
    let mut expected = plane(&display, affine_scroll(record)?)?;
    expected.extend(picture.tiles(&record.vram)?);
    expected.push(picture.colours(&record.cgram)?);
    Ok((display, picture, expected))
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
