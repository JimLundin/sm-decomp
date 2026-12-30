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

const HALL: &str = "chain-any-0010-DF8D";
const START: usize = 24;
const CUT: u64 = 445;
const FIELD: &str = "mounted-vent.published-oam";

fn vent_turn(rows: &mut crate::replay::played::rows::Rows) -> Result<Turn, Outcome> {
    let previous = rows.record(CUT - 1)?;
    let current = rows.record(CUT)?;
    let place = rows.place(CUT)?;
    assert_eq!(
        place.borrowed(),
        RowLocation::new("chain-any-0011-DF45", 166)
    );
    Ok(Turn {
        controller: seed_controller(&previous)?,
        previous,
        current,
        cut: CUT,
        place,
    })
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn locked_vent_picture_ignores_a_hidden_tail_but_checks_a_shown_piece() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start(HALL, 0)?;
    play_span(&mut run, &mut rows, seed, 1..=CUT - 1)?;
    let turn = vent_turn(&mut rows)?;
    let prior = run.restore_room(CUT - 1)?;
    let _ = turn.fields(&mut run)?;
    let video = run.view()?.video;
    let display = crate::ppu::registers(&turn.current.ppu);
    let native = SpritePicture::published(&turn.current.oam, &display)?;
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
    let mutated = hidden_changed(video, hidden);
    let changed = compare(&mutated)?;
    assert!(
        changed.native == baseline.native && changed.held == baseline.held,
        "hidden vent attributes do not change the visible draw"
    );

    let moved = visible_changed(mutated, visible);
    let difference = visible_difference();
    assert_eq!(compare(&moved).map(|_| ()), difference);

    let contested = contested_video(video, visible, span.end);
    assert_eq!(compare(&contested).map(|_| ()), difference);
    Ok(())
}

fn hidden_changed(video: &RoomVideo, hidden: usize) -> RoomVideo {
    let mut mutated = video.clone();
    let hidden_entry = slot_mut(&mut mutated, hidden);
    *hidden_entry = OamEntry {
        tile: hidden_entry.tile ^ 1,
        attributes: hidden_entry.attributes ^ 0x0e,
        ..*hidden_entry
    };
    mutated
}

fn visible_changed(mut video: RoomVideo, visible: usize) -> RoomVideo {
    let visible_entry = slot_mut(&mut video, visible);
    *visible_entry = OamEntry {
        x: visible_entry.x ^ 1,
        ..*visible_entry
    };
    video
}

fn visible_difference() -> Result<(), Outcome> {
    Err(Outcome::Difference {
        cut: CUT,
        field: FIELD.into(),
    })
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
    let free = objects.low.get_mut(first_free..).expect("free OAM slots");
    for (offset, entry) in free.iter_mut().enumerate() {
        let slot = first_free.strict_add(offset);
        *entry = OamEntry { x: 0, y, ..*entry };
        objects
            .high
            .get_mut(slot / 4)
            .expect("a high OAM byte")
            .bitor_assign(3 << (slot % 4).strict_mul(2));
    }
    contested
}
