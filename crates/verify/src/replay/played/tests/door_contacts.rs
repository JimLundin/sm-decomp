use super::{Playback, Replay, sources};
use crate::replay::{
    compared,
    played::{self as witness, hud},
    weapons,
};
use game::production::{PowerRoomSnapshot, SceneFrame, SceneOutputs, contacts, played};

#[test]
#[ignore = "pinned record cache, ordinary Power and the two Ceres doors"]
fn ordinary_door_visits_follow_the_shot_from_launch_to_retirement() {
    let sources = sources();
    let lock = witness::read_lock(&sources).unwrap();
    let mut rows = witness::open_rows(&sources, &lock, "chain-any-0003-DFD7").unwrap();
    let seed = rows.record(156).unwrap();
    let content = witness::ordinary::Content::load(&sources.rom).unwrap();
    let power = weapons::Content::load(&sources.rom).unwrap();
    let witnesses = rows.witnesses().unwrap();
    let mut run = witness::Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = witness::seed_controller(&seed).unwrap();
    let initial = weapons::ordinary_input(&seed.wram, &power, &[]).unwrap();
    let snapshot = PowerRoomSnapshot {
        room: run.room_snapshot(),
        shots: Box::new(weapons::seed(&seed.wram, &power).unwrap()),
    };
    let admission = contacts::Admission::Placed {
        policy: None,
        pending_aim: initial.update.cannon.pending_aim,
    };
    let live = run
        .played
        .admit_contacts(
            snapshot,
            Box::new(power.weapons.clone()),
            projectiles::Rules::REFERENCE,
            admission,
        )
        .unwrap();
    run.replace_production(live);
    let mut replay = Replay::new(Playback::new(seed, controller, 157..=166));
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut).unwrap();
        let entering = &turn.previous.wram;
        let doors = run.view().unwrap().state.passage.doors.clone();
        let passing = run.room_work(turn).unwrap();
        let inputs = run.room_inputs(turn, &doors).unwrap();
        let seed = run.room.as_ref().unwrap();
        let room = played::Frame {
            inputs: &inputs,
            passing: &passing,
            hud: hud::frame(&seed.hud, turn.controller),
        };
        let facts = weapons::contact_facts(entering).unwrap();
        let weapon = weapons::ordinary_input(entering, &power, &[]).unwrap();
        let input = SceneFrame::DoorContacts(contacts::Cut {
            room: room.into(),
            permissions: facts,
            bypass: actors::population::participation::Bypass::None,
            weapon: &weapon.update,
            terrain: &weapon.world,
        });
        let output = run.production.advance(input.into()).unwrap();
        let Some(SceneOutputs::DoorContacts(report)) = output.scene else {
            panic!()
        };
        assert_eq!(report.visits.len(), 2, "visit count at {cut}");
        let expected = weapons::ordinary_input(entering, &power, &[0, 1]).unwrap();
        for (receipt, door) in report.visits.iter().zip(expected.opportunities) {
            assert_eq!(receipt.slot.ordinal(), door.actor.0, "door at {cut}");
            assert_eq!(receipt.occurrence(), door.occurrence.0, "order at {cut}");
            assert_eq!(receipt.conditions, door.conditions, "conditions at {cut}");
            assert_eq!(receipt.shape, door.door, "shape at {cut}");
            let hit =
                (cut == 160 && receipt.slot.ordinal() == 1).then_some(projectiles::ShotSlot::Slot0);
            assert_eq!(receipt.consumed, hit, "contact at {cut}");
        }
        let expected = weapons::expected(&turn.current.wram, &power).unwrap();
        let actual =
            weapons::initial(run.production.state().projectiles.as_deref().unwrap()).unwrap();
        assert_eq!(compared(cut, &expected, &actual), Ok(()));
    }
}
