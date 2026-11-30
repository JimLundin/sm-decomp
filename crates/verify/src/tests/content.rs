use core::num::Wrapping;
use import::rom::Rom;
use run_progress::{Pickup, Supply};
use std::collections::{BTreeMap, BTreeSet};

fn player_rom() -> Rom {
    let path = std::env::var_os("SM_ROM").expect("SM_ROM required for content checks");
    let image = std::fs::read(path).expect("player ROM readable");
    Rom::new(image).unwrap_or_else(|_| panic!("player ROM identity"))
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_pinned_cartridge_supplies_the_required_content() {
    assert!(crate::replay::cartridge::from_rom(&player_rom()).is_ok());
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_selectable_pose_has_a_unique_valid_clip() {
    use samus_appearance::{Control, Instruction};
    let assets = crate::replay::cartridge::from_rom(&player_rom()).unwrap();
    let poses = &assets.samus_motion.figures;
    assert_eq!(poses.len(), data::assets::samus::map::MAP.len());
    for (at, imported) in poses.iter().enumerate() {
        assert!(
            poses
                .iter()
                .skip(at.saturating_add(1))
                .all(|other| other.figure != imported.figure)
        );
        let shown = |step| matches!(imported.clip.at(step), Some(Instruction::Show(_)));
        for instruction in &imported.clip.instructions {
            assert!(match *instruction {
                Instruction::Control(Control::Again(to)) => shown(to),
                Instruction::Control(Control::Branch(branch)) =>
                    shown(branch.spin) && shown(branch.space_jump) && shown(branch.screw_attack),
                Instruction::Show(_)
                | Instruction::Control(
                    Control::Rest | Control::Breathe | Control::End | Control::EndUnlessJump,
                ) => true,
            });
        }
    }
}

fn census() -> &'static import::Census {
    &crate::replay::cartridge::with_places(&player_rom())
        .unwrap()
        .1
        .census
}

#[test]
#[ignore = "requires the player's ROM"]
fn all_room_versions_decode() {
    let census = census();
    assert_eq!(census.rooms, 261);
    assert_eq!(census.versions, 322);
    assert_eq!(census.unlinked_versions, 2);
}

#[test]
#[ignore = "requires the player's ROM"]
fn all_placed_items_count_a_hundred_percent() {
    use game::production::{
        AdvanceInput, Production, ProductionContent, ProductionRules, ProductionSeed,
    };
    use game::state::owned::OwnedState;
    use run_progress::{Progress, Report, Rules};
    let population = census();
    let mut tanks = BTreeMap::<String, (usize, BTreeSet<u16>)>::new();
    let mut one_off = 0_usize;
    for item in population.items.values() {
        match *item {
            Pickup::Tank { supply, amount } => {
                let (count, amounts) = tanks.entry(format!("{supply:?}")).or_default();
                *count = count.saturating_add(1);
                amounts.insert(amount.0);
            }
            Pickup::Item(_) | Pickup::Beam(_) => one_off = one_off.saturating_add(1),
        }
    }
    let tank =
        |supply: Supply, count, amount| (format!("{supply:?}"), (count, BTreeSet::from([amount])));
    assert_eq!(population.items.len(), 100);
    assert_eq!(one_off, 16);
    assert_eq!(
        tanks,
        BTreeMap::from([
            tank(Supply::Energy, 14, 100),
            tank(Supply::Reserve, 4, 100),
            tank(Supply::Missiles, 46, 5),
            tank(Supply::SuperMissiles, 10, 5),
            tank(Supply::PowerBombs, 10, 5)
        ])
    );
    let rules = Rules::reference();
    let mut production = Production::admit(
        ProductionSeed::Progress(Box::default()),
        ProductionContent::Progress,
        ProductionRules::Progress(rules),
    )
    .unwrap();
    let reports: Vec<_> = population
        .items
        .iter()
        .map(|(&location, &pickup)| Report::Taken {
            pickup,
            location: Some(location),
        })
        .collect();
    production
        .advance(AdvanceInput::Progress(&reports))
        .unwrap();
    let OwnedState::Progress(progress) = production.state() else {
        panic!("progress owner")
    };
    assert_eq!(
        progress.inventory.item_percentage(&Rules::reference()),
        Wrapping(100)
    );
    assert_ne!(**progress, Progress::default());
}
