#![cfg(test)]

use super::{
    DrawComparison, Lane, OAM_SPRITES, Outcome, PictureVideos, RoomVideo, SpritePicture, Turn,
};
use crate::replay::played::ReplayStop;
use crate::replay::played::{
    rows::{Playback, RowLocation},
    seed_controller,
    tests::RoomFixture,
};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn locked_vent_picture_ignores_a_hidden_tail_but_checks_a_shown_piece() -> Result<(), Outcome> {
    const HALL: &str = "chain-any-0010-DF8D";
    const START: usize = 24;
    const CUT: u64 = 445;
    const FIELD: &str = "mounted-vent.published-oam";

    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start(HALL, 0)?;
    let controller = seed_controller(&seed)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=CUT - 1))?,
        ReplayStop::expected_end(CUT - 1)
    );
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
    let visible = (START..OAM_SPRITES)
        .find(|&slot| !native.placements(slot..slot.saturating_add(1)).is_empty())
        .unwrap();
    let hidden = (visible.saturating_add(1)..OAM_SPRITES)
        .find(|&slot| native.placements(slot..slot.saturating_add(1)).is_empty())
        .unwrap();
    let span = START..hidden.saturating_add(1);
    let compare = |candidate: &RoomVideo| {
        DrawComparison::at(
            PictureVideos {
                produced: candidate,
                held: prior.view()?.video,
            },
            &turn,
            Lane::Published,
        )?
        .compare(CUT, FIELD, span.clone())
    };
    let baseline = compare(video)?;
    let mut mutated = video.clone();
    mutated.video.memory.oam.low[hidden].tile ^= 1;
    mutated.video.memory.oam.low[hidden].attributes ^= 0x0e;
    let changed = compare(&mutated)?;
    assert_eq!(
        changed.native, baseline.native,
        "hidden vent attributes do not change the visible draw"
    );
    assert_eq!(
        changed.held, baseline.held,
        "hidden vent attributes do not change the visible draw"
    );

    mutated.video.memory.oam.low[visible].x ^= 1;
    let difference = Err(Outcome::Difference {
        cut: CUT,
        field: FIELD.into(),
    });
    assert_eq!(compare(&mutated).map(|_| ()), difference);

    let mut contested = video.clone();
    let objects = &mut contested.video.memory.oam;
    let y = objects.low[visible].y;
    for slot in span.end..OAM_SPRITES {
        objects.low[slot].x = 0;
        objects.low[slot].y = y;
        objects.high[slot / 4] |= 3 << (slot % 4).strict_mul(2);
    }
    assert_eq!(compare(&contested).map(|_| ()), difference);
    Ok(())
}
