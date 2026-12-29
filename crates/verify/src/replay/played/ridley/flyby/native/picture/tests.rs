#![cfg(test)]

use super::{super::display, super::plane, super::published, *};
use crate::replay::compared;
use crate::replay::played::ReplayStop;
use crate::replay::played::{rows::Playback, seed_controller, tests::RoomFixture};
use game::state::video::{
    BgMode, CgramWord, Mode7, Mode7Select, NmiBatch, Scroll, Video, VideoMemory, Vram,
};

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
    let first_native = native(&first)?;
    compare(&first, &first_native.picture, &first_native.expected, live)?;
    let Disturbance { at, shown_slot } = first_controls(&first, &first_native, live)?;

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
    let last_native = native(&last)?;
    let resumed_video = resumed.view()?.video.video.as_ref().clone();
    compare(
        &last,
        &last_native.picture,
        &last_native.expected,
        &resumed_video,
    )?;
    last_controls(
        &last,
        &last_native,
        resumed_video,
        Disturbance { at, shown_slot },
    )?;
    Ok(())
}

struct Disturbance {
    at: usize,
    shown_slot: usize,
}

fn first_controls(
    first: &FrameRecord,
    native: &NativePicture,
    live: &Video,
) -> Result<Disturbance, Outcome> {
    let NativePicture {
        picture, expected, ..
    } = native;
    let check = |video: &Video| compare(first, picture, expected, video);
    let (spare_slot, _) = FLYBY_COLOURS
        .zip(picture.colours)
        .find(|&(_, shown)| shown == Sample::Unused)
        .unwrap();
    let committed = live.committed;
    let mode7 = committed.mode7;
    let batch_registers = live.batch.registers;
    let batch_mode7 = batch_registers.mode7;
    let Mode7Select(live_select) = mode7.select;
    let spare = Video {
        memory: VideoMemory {
            cgram: flipped_colour(&live.memory.cgram, spare_slot),
            ..live.memory.clone()
        },
        committed: Registers {
            mode7: Mode7 {
                select: Mode7Select(live_select ^ 0x04),
                ..mode7
            },
            ..committed
        },
        batch: NmiBatch {
            registers: Registers {
                mode7: Mode7 {
                    matrix: [0; 4],
                    ..batch_mode7
                },
                ..batch_registers
            },
            ..live.batch.clone()
        },
        ..live.clone()
    };
    check(&spare)?;

    let (shown_slot, _) = FLYBY_COLOURS
        .zip(picture.colours)
        .find(|&(_, shown)| shown == Sample::Fetched)
        .unwrap();
    let visible = Video {
        memory: VideoMemory {
            cgram: flipped_colour(&live.memory.cgram, shown_slot),
            ..live.memory.clone()
        },
        ..live.clone()
    };
    assert_eq!(
        check(&visible),
        Err(change(1158, "ridley.flyby.body.cgram"))
    );
    register_controls(first, native, live);
    let [mask, ..] = picture.cells;
    assert_ne!(mask, 0);
    let [first_tiles, ..] = TILES;
    let at = first_tiles
        .start
        .strict_add(usize::try_from(mask.trailing_zeros()).unwrap());
    let altered = Video {
        memory: VideoMemory {
            vram: flipped_word(&live.memory.vram, at),
            ..live.memory.clone()
        },
        ..live.clone()
    };
    assert_eq!(check(&altered), Err(change(1158, "ridley.flyby.tiles.0")));
    Ok(Disturbance { at, shown_slot })
}

fn register_controls(first: &FrameRecord, native: &NativePicture, live: &Video) {
    let check = |video: &Video| compare(first, &native.picture, &native.expected, video);
    let committed = live.committed;
    let mode7 = committed.mode7;
    let batch_registers = live.batch.registers;
    let [centre_x, centre_y] = mode7.centre;
    let changed = Video {
        committed: Registers {
            mode7: Mode7 {
                centre: [centre_x.strict_add(1), centre_y],
                ..mode7
            },
            ..committed
        },
        ..live.clone()
    };
    assert_eq!(check(&changed), Err(change(1158, "ridley.flyby.pivot")));
    let [first_scroll, second_scroll, third_scroll, fourth_scroll] = batch_registers.scroll;
    let modified = Video {
        batch: NmiBatch {
            registers: Registers {
                scroll: [
                    Scroll {
                        y: first_scroll.y ^ 0x0400,
                        ..first_scroll
                    },
                    second_scroll,
                    third_scroll,
                    fourth_scroll,
                ],
                ..batch_registers
            },
            ..live.batch.clone()
        },
        ..live.clone()
    };
    assert_eq!(check(&modified), Err(change(1158, "ridley.flyby.scroll")));
    let Mode7Select(native_select) = native.display.mode7.select;
    let adjusted = Video {
        committed: Registers {
            mode7: Mode7 {
                select: Mode7Select(native_select ^ 0x40),
                ..mode7
            },
            ..committed
        },
        ..live.clone()
    };
    assert_eq!(check(&adjusted), Err(change(1158, "ridley.flyby.aperture")));
}

fn last_controls(
    last: &FrameRecord,
    native: &NativePicture,
    resumed_video: Video,
    Disturbance { at, shown_slot }: Disturbance,
) -> Result<(), Outcome> {
    let check_last = |video: &Video| compare(last, &native.picture, &native.expected, video);
    let resumed_committed = resumed_video.committed;
    let Mode7Select(resumed_select) = resumed_committed.mode7.select;
    let disturbed = Video {
        memory: VideoMemory {
            vram: flipped_word(&resumed_video.memory.vram, at),
            cgram: flipped_colour(&resumed_video.memory.cgram, shown_slot),
            ..resumed_video.memory.clone()
        },
        committed: Registers {
            mode7: Mode7 {
                matrix: [1; 4],
                centre: [2; 2],
                select: Mode7Select(resumed_select ^ 0xc3),
            },
            ..resumed_committed
        },
        ..resumed_video
    };
    check_last(&disturbed)?;

    let disturbed_committed = disturbed.committed;
    let affine = Video {
        committed: Registers {
            mode: BgMode::AFFINE,
            ..disturbed_committed
        },
        ..disturbed
    };
    assert_eq!(check_last(&affine), Err(change(1270, "ridley.flyby.plane")));
    Ok(())
}

fn flipped(words: &[u16], at: usize) -> Vec<u16> {
    let (before, rest) = words.split_at_checked(at).expect("flipped word");
    let (&word, after) = rest.split_first().expect("flipped word");
    before
        .iter()
        .copied()
        .chain([word ^ 1])
        .chain(after.iter().copied())
        .collect()
}

fn flipped_word(vram: &Vram, at: usize) -> Vram {
    Vram::try_from(flipped(vram.as_slice(), at)).expect("flipped VRAM")
}

fn flipped_colour<const COLOURS: usize>(
    cgram: &[CgramWord; COLOURS],
    at: usize,
) -> [CgramWord; COLOURS] {
    let words: Vec<u16> = cgram.iter().map(|&CgramWord(word)| word).collect();
    let colours: Vec<CgramWord> = flipped(&words, at).into_iter().map(CgramWord).collect();
    colours.try_into().expect("flipped colours")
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
