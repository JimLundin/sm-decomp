use super::{Outcome, Run, Turn, data_failure};
use game::exact::light;

pub(super) fn advance(run: &mut Run, turn: &Turn) -> Result<(), Outcome> {
    match &run.paired_gameplay {
        None => {
            let _ = turn.fields(run)?;
            Ok(())
        }
        Some(pair) => {
            let before = turn.cut.saturating_sub(1);
            let mut resumed = run.restore_room(before)?;
            resumed.replace_production(pair.right.clone());
            let _ = turn.advance_checked(&mut resumed)?;
            let _ = turn.fields(run)?;
            check_light(run, &resumed, turn)
        }
    }
}

fn check_light(live: &Run, resumed: &Run, turn: &Turn) -> Result<(), Outcome> {
    let left = live.view()?;
    let right = resumed.view()?;
    let prepared = light::read(&left.video.video.batch.registers);
    let shown = light::read(&left.video.video.committed);
    let video = &right.video.video;
    if left.state == right.state
        && light::read(&video.batch.registers) == prepared
        && light::read(&video.committed) == shown
        && right.video.published_light == shown
        && (turn.place.local_cut != 239 || prepared != shown)
    {
        Ok(())
    } else {
        Err(data_failure(Some(turn.cut), "resumed Blackout light"))
    }
}
