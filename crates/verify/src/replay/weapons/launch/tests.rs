use super::{
    ExpectedReader, Input, InputReader, LAUNCH, ORIGIN, Observation, Outcome, Production, actual,
    admit, cartridge, prepare, record,
};
use crate::replay::{
    REPLAY_INDEX_TEXT, compared,
    index::{Borrowed, Case, Checkpoints, Index, IndexFault},
    played::tests::sources,
};
use game::production::ProjectileFrame;
use projectiles::{ShotCooldown, ShotCount, ShotSlot};

fn recipe() -> Case<Borrowed> {
    Index::parse(REPLAY_INDEX_TEXT)
        .unwrap()
        .cases
        .into_iter()
        .find(|case| case.id.as_str() == "weapons/ordinary-power-launch")
        .unwrap()
}

#[test]
fn the_launch_schedule_only_admits_the_single_weapon_observation() {
    let index = Index::parse(REPLAY_INDEX_TEXT).unwrap();
    let case = recipe();
    let invalid = Err(IndexFault::InvalidCase(case.id.clone()));
    let mut changed = case.clone();
    changed.end.cut_inclusive = LAUNCH + 1;
    assert_eq!(changed.validate(&index.operations), invalid);
    changed = case.clone();
    changed
        .expectations
        .outputs
        .push("contact.consumed-markers".to_owned());
    assert_eq!(changed.validate(&index.operations), invalid);
    changed = case.clone();
    changed
        .borrowed
        .first_mut()
        .unwrap()
        .fields
        .push("weapons.state".to_owned());
    assert_eq!(changed.validate(&index.operations), invalid);
    changed = case;
    changed.checkpoints = Checkpoints::Omitted;
    assert_eq!(changed.validate(&index.operations), invalid);
}

fn different(expected: &[Observation], actual: &[Observation]) {
    assert_eq!(
        compared(LAUNCH, expected, actual),
        Err(Outcome::Difference {
            cut: LAUNCH,
            field: "weapons.state".to_owned(),
        })
    );
}

fn shots(game: &Production) -> &projectiles::State {
    game.state().projectiles.as_deref().unwrap()
}

fn first(game: &Production) -> &projectiles::ShotBody {
    shots(game).slots[ShotSlot::Slot0].body().unwrap()
}

fn perturbations(
    input: &Input,
    before: &Production,
    expected: &[Observation],
    reference: &Production,
) {
    use types::save_files::{Binding, Control};
    let shoot = match input.physical.bindings[Control::Shoot] {
        Binding::Button(button) => Some(button),
        Binding::Unrecognized(_) => None,
    }
    .unwrap();
    let mut held = input.clone();
    held.physical.sample.pressed.remove(shoot);
    let mut released = held.clone();
    released.physical.sample.held.remove(shoot);
    let mut lift = input.clone();
    lift.muzzle.lift = lift.muzzle.lift.saturating_add(1);
    let mut still = input.clone();
    still.inheritance.right = projectiles::Inheritance::stationary().right;
    let changed = |sample: &Input| {
        let mut trial = before.restore_from(&before.save().unwrap()).unwrap();
        let bus = trial
            .advance(ProjectileFrame::Power(sample).into())
            .unwrap();
        different(expected, &actual(&trial, &bus, LAUNCH).unwrap());
        trial
    };
    assert_eq!(shots(&changed(&held)).cooldown, ShotCooldown(25));
    assert_eq!(shots(&changed(&released)).count, ShotCount(0));
    assert_ne!(
        first(&changed(&lift)).position.y,
        first(reference).position.y
    );
    assert_ne!(
        first(&changed(&still)).position.x,
        first(reference).position.x
    );
}

#[test]
#[ignore = "private pinned indexed captures"]
fn only_the_comparator_needs_the_result_of_the_first_shot() {
    let sources = sources();
    let mut visit = admit(&recipe(), &sources).unwrap();
    let before = visit.production.save().unwrap();
    let entering = visit.production.restore_from(&before).unwrap();
    assert_eq!(shots(&entering).count, ShotCount(0));
    let bus = visit.inputs.advance(&mut visit.production, LAUNCH).unwrap();
    let saved = visit.production.save().unwrap();
    let observed = actual(&visit.production, &bus, LAUNCH).unwrap();
    let tape = if let InputReader::Power(tape) = &visit.inputs {
        Some(tape)
    } else {
        None
    }
    .unwrap();
    assert_eq!(
        tape.at(ORIGIN).err(),
        Some(super::data_failure(
            Some(ORIGIN),
            "cut outside recorded tape"
        ))
    );
    assert_eq!(
        tape.at(LAUNCH + 1).err(),
        Some(super::data_failure(
            Some(LAUNCH + 1),
            "cut outside recorded tape"
        ))
    );
    let input = tape.at(LAUNCH).unwrap();
    let comparison = if let ExpectedReader::Power(expected) = &mut visit.expected {
        Some(expected)
    } else {
        None
    }
    .unwrap();
    let expected = comparison.read(LAUNCH).unwrap();
    assert_eq!(compared(LAUNCH, &expected, &observed), Ok(()));
    let future = record(&mut comparison.cache, LAUNCH).unwrap();
    let imported = cartridge::with_places(&cartridge::open(&sources.rom).unwrap()).unwrap();
    assert_eq!(
        prepare(&future, imported).err(),
        Some(super::data_failure(
            Some(LAUNCH),
            "ordinary shot entering poll"
        ))
    );
    assert_eq!(
        super::super::seed(&future.wram, &comparison.content).err(),
        Some(super::super::unsupported(
            "weapons occupied start needs independent retained appearance"
        ))
    );
    let mut wrong = super::super::decode(&future.wram, &comparison.content).unwrap();
    assert_eq!(wrong.count, ShotCount(1));
    assert_eq!(wrong.cooldown, ShotCooldown(15));
    wrong.cooldown = ShotCooldown(16);
    let fault = [super::super::project_shots(&wrong).unwrap()];
    for _ in 0..2 {
        different(&fault, &observed);
        perturbations(input, &entering, &expected, &visit.production);
        let mut restored = visit.production.restore_from(&before).unwrap();
        let retried = restored
            .advance(ProjectileFrame::Power(input).into())
            .unwrap();
        assert_eq!(retried, bus);
        assert_eq!(restored.save().unwrap(), saved);
        let repeated = actual(&restored, &retried, LAUNCH).unwrap();
        different(&fault, &repeated);
        assert_eq!(compared(LAUNCH, &expected, &repeated), Ok(()));
    }
}
