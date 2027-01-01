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

pub(super) fn check_held_entry(run: &mut Run, turn: &Turn) -> Result<(), Outcome> {
    use super::receiver::{Input, fresh, transfer};
    use game::production::played::PictureSinks;
    use render::light::ScreenLight;
    use rooms::doors::PassagePublication;

    let receiver = fresh(run);
    let input = Input::read(run, turn)?;
    assert!(
        input.observed().publishes == PassagePublication::Publishes,
        "entry normally publishes"
    );
    let held = input.timing(game::production::played::passage::Timing {
        publishes: PassagePublication::Held,
        ..input.observed()
    });
    for displayed in [ScreenLight::BLACK, ScreenLight::FULL] {
        let mut room = run.room_snapshot();
        light::write(&mut room.video.video.committed, displayed);
        let _ = room.video.published_light.take();
        let missing = transfer(run.played.admit(room.clone()).unwrap(), &receiver);
        check_missing(missing, &held);
        let _ = room.video.published_light.replace(ScreenLight::BLACK);
        let mut direct = run.played.admit(room).unwrap();
        let mut restored = transfer(direct.clone(), &receiver);
        assert!(
            held.advance(&mut restored, PictureSinks::ENCODE).unwrap()
                == held.advance(&mut direct, PictureSinks::ENCODE).unwrap(),
            "held blackout output"
        );
        check_release(restored, direct, &receiver, &input)?;
    }
    Ok(())
}

fn check_release(
    sender: super::Production,
    mut direct: super::Production,
    receiver: &game::production::RoomAdmission,
    input: &super::receiver::Input,
) -> Result<(), Outcome> {
    use game::production::played::PictureSinks;
    use render::light::ScreenLight;

    let mut resumed = super::receiver::transfer(sender, receiver);
    let live = super::room(&resumed)?.state.blackout.as_ref().unwrap();
    assert!(
        live.is_publication_pending() && live.scene().published.light == ScreenLight::BLACK,
        "entry holds the prepared light"
    );
    let release = input.timing(super::played::passage::Timing {
        work_begun: super::played::passage::WorkStart::Continues,
        ..input.observed()
    });
    let output = release.advance(&mut direct, PictureSinks::ENCODE).unwrap();
    assert!(
        release.advance(&mut resumed, PictureSinks::ENCODE).unwrap() == output,
        "released blackout output"
    );
    assert!(resumed == direct, "released blackout room");
    let after = super::room(&resumed)?.state.blackout.as_ref().unwrap();
    assert!(
        !after.is_publication_pending() && after.scene().published.light == ScreenLight::FULL,
        "the continuation releases the light"
    );
    Ok(())
}

fn check_missing(mut missing: super::Production, held: &super::receiver::Input) {
    use game::production::{ProductionFault, Unsupported, blackout::Fault, played::PictureSinks};
    let before = missing.save().unwrap();
    let refusal = ProductionFault::Unsupported(Unsupported::Blackout(Fault::Picture));
    assert!(
        held.advance(&mut missing, PictureSinks::ENCODE).err() == Some(refusal),
        "missing brightness refuses the blackout picture"
    );
    assert!(
        missing.save().unwrap() == before,
        "missing brightness refuses before changing the room"
    );
}
