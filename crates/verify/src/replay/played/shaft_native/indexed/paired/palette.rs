use super::{Outcome, Run, Turn, Witness, data_failure, tests};
use crate::replay::played::{RoomTurnCursor, colours::compare_publication};
use game::state::video::CgramWord;

pub(super) fn resume<'a>(run: &Run<'a>, turn: &Turn) -> Result<Run<'a>, Outcome> {
    let pair = run.paired_gameplay.as_ref().expect("discarded room output");
    let mut resumed = run.restore_room(turn.cut.saturating_sub(1))?;
    resumed.replace_production(pair.right.clone());
    let _ = turn.advance_checked(&mut resumed)?;
    let video = resumed.view()?.video;
    let visible = run.view()?.video.video.memory.cgram;
    if video.video.memory.cgram == visible
        && video.published_palette.as_ref().map(render::Palette::bits)
            == Some(visible.map(CgramWord::bits))
    {
        Ok(resumed)
    } else {
        Err(data_failure(
            Some(turn.cut),
            "held room palette after discard",
        ))
    }
}

pub(super) fn held_changes(fixture: &tests::RoomFixture) -> Result<(), Outcome> {
    let (mut run, mut rows, previous) = fixture.start("chain-any-0006-E0B5", 0)?;
    let mut cursor = RoomTurnCursor::seeded(previous)?;
    let mut held = None;
    let mut releases = 0_usize;
    for cut in 1..=1634 {
        let turn = cursor.turn(rows.record(cut)?, cut, rows.place(cut)?);
        if cut == 1541 {
            run.pair_gameplay(Witness::new(&run, 1540, None)?);
        }
        let prior = held.take();
        if matches!(cut, 1617 | 1621 | 1625 | 1629 | 1633) {
            let resumed = resume(&run, &turn)?;
            check_hidden(&resumed, &turn)?;
            held = Some(resumed);
        }
        let _ = turn.advance(&mut run)?;
        if let Some(mut resumed) = prior {
            let _ = turn.advance_checked(&mut resumed)?;
            check_release(&run, &resumed, cut)?;
            releases = releases.saturating_add(1);
        }
        cursor.finish(turn.current);
    }
    if releases == 5 {
        Ok(())
    } else {
        Err(data_failure(None, "missing held palette release"))
    }
}

fn check_hidden(resumed: &Run, turn: &Turn) -> Result<(), Outcome> {
    let picture = resumed.view()?;
    let batch = &picture.video.video.batch.cgram;
    let premature = Outcome::Difference {
        cut: turn.cut,
        field: "doors.colours.published".into(),
    };
    if *batch == picture.state.palette.current.bits().map(CgramWord)
        && compare_publication(&turn.current, batch, turn.cut) == Err(premature)
    {
        Ok(())
    } else {
        Err(data_failure(
            Some(turn.cut),
            "premature palette escaped comparison",
        ))
    }
}

fn check_release(live: &Run, resumed: &Run, cut: u64) -> Result<(), Outcome> {
    let left = live.view()?;
    let right = resumed.view()?;
    let visible = right.video.video.memory.cgram;
    if left.state == right.state
        && left.video.video.memory.cgram == visible
        && visible == right.video.video.batch.cgram
    {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "resumed room palette at release"))
    }
}
