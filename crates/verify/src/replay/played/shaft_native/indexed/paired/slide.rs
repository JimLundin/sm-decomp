use super::{Outcome, Production, Run, Turn, Witness, played, receiver, room};
use crate::replay::played::{RoomTurnCursor, room_video::compare_shaft_scroll, tests::RoomFixture};

pub(super) fn check_switches(fixture: &RoomFixture) -> Result<(), Outcome> {
    let (mut run, mut rows, seed) = fixture.start(super::super::super::HALL, 0)?;
    let mut cursor = RoomTurnCursor::seeded(seed)?;
    for cut in 1..=169 {
        let turn = cursor.turn(rows.record(cut)?, cut, rows.place(cut)?);
        let _ = turn.advance(&mut run)?;
        cursor.finish(turn.current);
    }
    let receiver = receiver::fresh(&run);
    let discarded = Witness::new(&run, 169, None)?.display;
    let mut hidden = run.production.clone();
    for cut in 170..=233 {
        let turn = cursor.turn(rows.record(cut)?, cut, rows.place(cut)?);
        let input = receiver::Input::read(&mut run, &turn)?;
        let mut enabled = switched_on(hidden.clone(), &receiver);
        let mut disabled = receiver::transfer(run.production.clone(), &receiver);
        let _ = input.advance(&mut hidden, discarded).unwrap();
        let _ = input.advance(&mut disabled, discarded).unwrap();
        let _ = input
            .advance(&mut enabled, played::RoomDisplay::Encode)
            .unwrap();
        let _ = input
            .advance(&mut run.production, played::RoomDisplay::Encode)
            .unwrap();
        check_picture(&turn, &run, &enabled)?;
        for branch in [&enabled, &disabled, &hidden] {
            check_room(&run, branch, cut)?;
        }
        cursor.finish(turn.current);
    }
    Ok(())
}

fn switched_on(hidden: Production, receiver: &game::production::RoomAdmission) -> Production {
    use game::{production::RoomAdmission, state::video::Scroll};
    let restored = receiver::transfer(hidden, receiver);
    let mut snapshot = RoomAdmission::into_room(restored).unwrap();
    let output = &mut snapshot.video.video;
    output
        .batch
        .registers
        .set_back_scroll(Scroll { x: 127, y: 97 });
    output.committed.set_back_scroll(Scroll { x: 251, y: 101 });
    receiver.admit(snapshot).unwrap()
}

fn check_picture(turn: &Turn, run: &Run, enabled: &Production) -> Result<(), Outcome> {
    let current = run.view()?;
    compare_shaft_scroll(&current.video.video, &turn.current, turn.cut)?;
    compare_shaft_scroll(&room(enabled)?.video.video, &turn.current, turn.cut)
}

fn check_room(run: &Run, branch: &Production, cut: u64) -> Result<(), Outcome> {
    let expected = run.view()?;
    let actual = room(branch)?;
    assert!(actual.state == expected.state, "switched room at {cut}");
    assert!(
        actual.video.picture == expected.video.picture,
        "prepared background at {cut}"
    );
    assert!(
        actual.video.published_back == expected.video.published_back,
        "visible background at {cut}"
    );
    assert!(actual.clock == expected.clock, "room clock at {cut}");
    assert!(actual.progress == expected.progress, "progress at {cut}");
    Ok(())
}
