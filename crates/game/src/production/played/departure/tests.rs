use crate::production::played::tests;
use run_progress::{Pickup, Report, Rules};
use types::WholeEnergy;
use types::supplies::{Ammo, Stock, Supply};

#[test]
fn the_tank_request_updates_health_without_adding_energy_to_progress() {
    let mut room = tests::state(Vec::new());
    room.health.energy.whole = WholeEnergy::new(61).unwrap();
    room.health.energy.fraction = 0x8000;
    room.progress.inventory.supplies.ammunition[Ammo::Missiles] = Stock {
        count: 3,
        capacity: 5,
    };
    let health = room.health;
    let mut expected = room.progress.clone();
    let capacity = WholeEnergy::new(199).unwrap();
    expected.inventory.supplies.energy_capacity = capacity;
    let rules = Rules::reference();
    room.record_progress(
        &rules,
        &[Report::Taken {
            pickup: Pickup::Tank {
                supply: Supply::Energy,
                amount: 100,
            },
            location: None,
        }],
    );
    assert_eq!(room.progress, expected);
    assert_eq!(room.health, health.refilled(capacity));
}

#[test]
fn checkpoint_restores_tank_progress_and_asks_for_the_next_fill() {
    use crate::production::{
        AdvanceInput, Production, ProductionContent, ProductionOutputs, ProductionRules,
        ProductionSeed,
    };
    let content = ProductionContent::Progress;
    let rules = ProductionRules::Progress(Rules::reference());
    let mut first = Production::admit(
        ProductionSeed::Progress(Box::default()),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let pickup = [Report::Taken {
        pickup: Pickup::Tank {
            supply: Supply::Energy,
            amount: 100,
        },
        location: None,
    }];
    let first_output = first.advance(AdvanceInput::Progress(&pickup)).unwrap();
    let checkpoint = first.save().unwrap();
    let mut restored = Production::restore(&checkpoint, content, rules).unwrap();
    assert_eq!(restored.state(), first.state());
    assert_eq!(
        first_output,
        ProductionOutputs::Progress(run_progress::Asked::FillEnergy(
            WholeEnergy::new(199).unwrap()
        ))
    );
    assert_eq!(
        restored.advance(AdvanceInput::Progress(&pickup)).unwrap(),
        ProductionOutputs::Progress(run_progress::Asked::FillEnergy(
            WholeEnergy::new(299).unwrap()
        ))
    );
}
