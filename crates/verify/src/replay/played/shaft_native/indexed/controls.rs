#![cfg(test)]

use super::{
    DrawComparison, Lane, OAM_SPRITES, Outcome, PictureVideos, RoomVideo, SpritePicture, Turn,
};
use crate::replay::played::{
    rows::RowLocation,
    seed_controller,
    tests::{RoomFixture, play_span},
};
use game::state::video::{OamEntry, Video};
use std::ops::BitOrAssign;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn locked_vent_picture_ignores_a_hidden_tail_but_checks_a_shown_piece() -> Result<(), Outcome> {
    const HALL: &str = "chain-any-0010-DF8D";
    const START: usize = 24;
    const CUT: u64 = 445;
    const FIELD: &str = "mounted-vent.published-oam";

    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start(HALL, 0)?;
    play_span(&mut run, &mut rows, seed, 1..=CUT - 1)?;
    let previous = rows.record(CUT - 1)?;
    let current = rows.record(CUT)?;
    let place = rows.place(CUT)?;
    assert_eq!(
        place.borrowed(),
        RowLocation::new("chain-any-0011-DF45", 166)
    );
    let turn = Turn {
        controller: seed_controller(&previous)?,
        previous: &previous,
        current: &current,
        cut: CUT,
        place: place.borrowed(),
    };
    let prior = run.restore_room(CUT - 1)?;
    let _ = turn.fields(&mut run)?;
    let video = run.view()?.video;
    let display = crate::ppu::registers(&current.ppu);
    let native = SpritePicture::published(&current.oam, &display)?;
    let VentSlots { visible, hidden } = vent_slots(&native, START);
    let span = START..hidden.saturating_add(1);
    let compare = |candidate: &RoomVideo| {
        DrawComparison::at(
            &PictureVideos {
                produced: Video::clone(&candidate.video),
                held: Video::clone(&prior.view()?.video.video),
            },
            &turn,
            Lane::Published,
        )?
        .compare(CUT, FIELD, span.clone())
    };
    let baseline = compare(video)?;
    let mut mutated = video.clone();
    let hidden_entry = slot_mut(&mut mutated, hidden);
    hidden_entry.tile ^= 1;
    hidden_entry.attributes ^= 0x0e;
    let changed = compare(&mutated)?;
    assert!(
        changed.native == baseline.native && changed.held == baseline.held,
        "hidden vent attributes do not change the visible draw"
    );

    slot_mut(&mut mutated, visible).x ^= 1;
    let difference = Err(Outcome::Difference {
        cut: CUT,
        field: FIELD.into(),
    });
    assert_eq!(compare(&mutated).map(|_| ()), difference);

    let contested = contested_video(video, visible, span.end);
    assert_eq!(compare(&contested).map(|_| ()), difference);
    Ok(())
}

fn slot_mut(video: &mut RoomVideo, slot: usize) -> &mut OamEntry {
    video
        .video
        .memory
        .oam
        .low
        .get_mut(slot)
        .expect("the vent slot is in OAM")
}

struct VentSlots {
    visible: usize,
    hidden: usize,
}

fn vent_slots(native: &SpritePicture, start: usize) -> VentSlots {
    let visible = (start..OAM_SPRITES)
        .find(|&slot| !native.placements(slot..slot.saturating_add(1)).is_empty())
        .unwrap();
    let hidden = (visible.saturating_add(1)..OAM_SPRITES)
        .find(|&slot| native.placements(slot..slot.saturating_add(1)).is_empty())
        .unwrap();
    VentSlots { visible, hidden }
}

fn contested_video(video: &RoomVideo, visible: usize, first_free: usize) -> RoomVideo {
    let mut contested = video.clone();
    let objects = &mut contested.video.memory.oam;
    let y = objects.low.get(visible).expect("the visible vent slot").y;
    for (slot, entry) in objects.low.iter_mut().enumerate().skip(first_free) {
        entry.x = 0;
        entry.y = y;
        objects
            .high
            .get_mut(slot / 4)
            .expect("a high OAM byte")
            .bitor_assign(3 << (slot % 4).strict_mul(2));
    }
    contested
}
