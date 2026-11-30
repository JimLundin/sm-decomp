use super::*;
use crate::replay::{
    Sources, admission, compare,
    index::{Index, Start},
    readers::ActualReader,
    runner, touched_cells,
};
use data::level::slope::{SHAPES, SQUARE_SHAPES, Slopes, Square, Surface};
use game::production::{ProductionContent, ProductionRules, ProductionSeed};

fn source() -> (PathBuf, PathBuf) {
    (
        PathBuf::from(std::env::var("SM_SEARCH_PACKET").unwrap()),
        PathBuf::from(std::env::var("SM_ROM").unwrap()),
    )
}
fn named_case(packet: &Path, id: &str) -> crate::replay::index::Case {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .into_iter()
        .find(|case| case.id.0 == id)
        .unwrap();
    assert!(matches!(case.start, Start::NativeOpportunity { .. }));
    if let Start::NativeOpportunity { path, .. } = &mut case.start {
        *path = packet.to_owned();
    }
    case
}
fn native_case(packet: &Path) -> crate::replay::index::Case {
    named_case(packet, "movement-native-occupied-first-search")
}
#[test]
fn native_projection_comes_from_the_case_alone() {
    let mut case = native_case(Path::new("input"));
    assert!(case.validate().is_ok());
    let projection = case.expectations.projection.take().unwrap();
    assert!(Packet::for_case(&case).is_none());
    case.expectations.projection = Some(projection);
    case.expectations.projection.as_mut().unwrap().member = "../inputs/world.bin".to_owned();
    assert!(Packet::for_case(&case).is_none());
}

fn retained(actual: &ActualReader) -> Option<&samus_movement::Outcome> {
    if let ActualReader::NativeSearch(Some(output)) = actual {
        Some(output)
    } else {
        None
    }
}
fn copy(packet: &Path, id: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("search-input-contract-{}-{id}", std::process::id()));
    std::fs::create_dir_all(root.join("inputs")).unwrap();
    std::fs::create_dir_all(root.join("expectations")).unwrap();
    for file in [
        "packet-pins.txt",
        "input-inventory.toml",
        "inputs/seed.bin",
        "inputs/frame.bin",
        "inputs/world.bin",
        "expectations/completed-request.toml",
    ] {
        std::fs::copy(packet.join(file), root.join(file)).unwrap();
    }
    let enemy = packet.join("expectations/enemy-stage.toml");
    if enemy.exists() {
        std::fs::copy(enemy, root.join("expectations/enemy-stage.toml")).unwrap();
    }
    root
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_contract() {
    let (packet, rom) = source();
    let case = native_case(&packet);
    let result = crate::replay::run(
        &case,
        &Sources {
            rom,
            ..Sources::default()
        },
    );
    assert_eq!(result.outcome, Outcome::Pass);
    assert_eq!(result.counts.cuts, 1);
    assert_eq!(result.counts.fields, 2);
    assert_eq!(result.counts.null_cuts, 0);
    assert_eq!(result.counts.null_fields, 0);
    assert_eq!(result.counts.restorations, 1);
    std::fs::write(
        std::env::var("SM_SEARCH_RECEIPT").unwrap(),
        toml::to_string(&result).unwrap(),
    )
    .unwrap();
}
fn expected_failure(packet: &Path, rom: PathBuf, case_id: &str, complete_name: &str) {
    let case = named_case(packet, case_id);
    let sources = Sources {
        rom,
        native: packet.parent().unwrap().to_owned(),
        ..Sources::default()
    };
    let mut baseline = admission::admit(&case, &sources).unwrap();
    runner::execute(
        &case,
        &baseline.inputs,
        &baseline.expected,
        &mut baseline.production,
        &mut baseline.actual,
        case.end.cut_inclusive,
    )
    .unwrap();
    for (id, remove) in [("complete-missing", true), ("complete-altered", false)] {
        let root = copy(packet, &format!("{case_id}-{id}"));
        let case = named_case(&root, case_id);
        let work_root = root.join("native-search-work-v2");
        std::fs::create_dir_all(&work_root).unwrap();
        for name in [
            "packet-pins.txt",
            "baseline-expected.toml",
            "intervention-expected.toml",
        ] {
            std::fs::copy(
                sources.native.join("native-search-work-v2").join(name),
                work_root.join(name),
            )
            .unwrap();
        }
        let mutation_sources = Sources {
            rom: sources.rom.clone(),
            native: root.clone(),
            ..Sources::default()
        };
        // Every failure exists before admission and the real production execution.
        let path = work_root.join(complete_name);
        if remove {
            std::fs::remove_file(path).unwrap();
        } else {
            std::fs::write(path, "format = 0\n").unwrap();
        }
        let mut admitted = admission::admit(&case, &mutation_sources).unwrap();
        let failure = runner::execute(
            &case,
            &admitted.inputs,
            &admitted.expected,
            &mut admitted.production,
            &mut admitted.actual,
            case.end.cut_inclusive,
        )
        .err()
        .unwrap();
        assert!(matches!(
            failure,
            Outcome::DataFailure {
                cut: Some(cut),
                ..
            } if cut == case.end.cut_inclusive
        ));
        assert!(
            admitted.production == baseline.production,
            "complete native production equality"
        );
        assert!(
            retained(&admitted.actual) == retained(&baseline.actual),
            "complete native output equality"
        );
        assert!(retained(&admitted.actual).is_some());
        std::fs::remove_dir_all(root).unwrap();
    }
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_expected_failure_preserves_complete_executed_state_and_output() {
    let (packet, rom) = source();
    expected_failure(
        &packet,
        rom,
        "movement-native-occupied-first-search",
        "baseline-expected.toml",
    );
}
#[test]
#[ignore = "private independently admitted native Touch packet"]
fn native_touch_expected_failure_preserves_complete_executed_state_and_output() {
    let packet = PathBuf::from(std::env::var("SM_TOUCH_PACKET").unwrap());
    let rom = PathBuf::from(std::env::var("SM_ROM").unwrap());
    expected_failure(
        &packet,
        rom,
        "movement-native-enemy-stop-terrain-absence",
        "intervention-expected.toml",
    );
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_corrupt_inputs_refuse_before_execution() {
    let (packet, rom) = source();
    for id in ["missing-input", "corrupt-input", "incompatible-admission"] {
        let root = copy(&packet, id);
        if id == "missing-input" {
            std::fs::remove_file(root.join("inputs/world.bin")).unwrap();
        } else if id == "corrupt-input" {
            let path = root.join("inputs/frame.bin");
            let mut bytes = std::fs::read(&path).unwrap();
            bytes[0] ^= 1;
            std::fs::write(path, bytes).unwrap();
        } else {
            std::fs::write(root.join("packet-pins.txt"), "invalid\n").unwrap();
        }
        assert!(matches!(
            load(
                &native_case(&root),
                &Sources {
                    rom: rom.clone(),
                    ..Sources::default()
                }
            ),
            Err(Outcome::DataFailure { cut: None, .. })
        ));
        std::fs::remove_dir_all(root).unwrap();
    }
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_actual_query_refusal_retains_complete_state_and_output() {
    let (packet, rom) = source();
    let case = native_case(&packet);
    let (mut inputs, _) = load(
        &case,
        &Sources {
            rom,
            ..Sources::default()
        },
    )
    .unwrap();
    let mut production = Production::admit(
        ProductionSeed::Movement(inputs.seed),
        ProductionContent::Movement(inputs.content.movement.clone()),
        ProductionRules::Movement(samus_movement::Rules::default()),
    )
    .unwrap();
    let output = inputs
        .advance(&mut production, case.end.cut_inclusive)
        .unwrap();
    let before = production.clone();
    let mut retained = Some(output.clone());
    // A room of one cell refuses the cells her step asks, so the candidate must not be retained.
    let air = data::level::cell::room_cell(data::level::Block::default(), None).unwrap();
    let slopes = Slopes::from_shapes(
        vec![Square::default(); SQUARE_SHAPES],
        vec![Surface::default(); SHAPES],
    );
    inputs.input.world = game::production::world::MovementWorld::new(
        world_blocks::RoomCells::new(1, vec![air]).unwrap(),
        game::production::room_loading::content([], &slopes).unwrap(),
        vec![],
    )
    .unwrap();
    let failure = inputs.advance(&mut production, case.end.cut_inclusive);
    if let Ok(output) = &failure {
        retained = Some(output.clone());
    }
    assert!(matches!(
        failure,
        Err(Outcome::Unsupported {
            cut: Some(cut),
            ..
        }) if cut == case.end.cut_inclusive
    ));
    assert!(
        production == before,
        "atomic complete native production retention"
    );
    assert!(
        retained == Some(output),
        "atomic complete native output retention"
    );
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_null_and_one_cell_omission_are_distinct() {
    let (packet, rom) = source();
    let case = native_case(&packet);
    let mut admitted = admission::admit(
        &case,
        &Sources {
            rom,
            ..Sources::default()
        },
    )
    .unwrap();
    runner::execute(
        &case,
        &admitted.inputs,
        &admitted.expected,
        &mut admitted.production,
        &mut admitted.actual,
        case.end.cut_inclusive,
    )
    .unwrap();
    let expected = admitted
        .expected
        .read(&case, case.end.cut_inclusive)
        .unwrap()
        .fields;
    assert!(compare::compare(&expected, &touched_cells::initial().unwrap()).is_err());
    let vanilla = retained(&admitted.actual).unwrap();
    let mut omitted = vanilla.clone();
    assert!(omitted.inside.pop().is_some());
    assert!(matches!(
        compare::compare(&expected, &touched_cells::actual(&omitted).unwrap()),
        Err(compare::CompareFault::Difference(field)) if field.starts_with("movement.inside")
    ));
    // Only the omitted cell differs: putting it back restores the complete native output.
    omitted.inside.clone_from(&vanilla.inside);
    assert!(
        &omitted == vanilla,
        "cell-only fault preserves remaining complete native output"
    );
}

#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_production_fault_receipt() {
    let (packet, rom) = source();
    let case = native_case(&packet);
    let result = crate::replay::run(
        &case,
        &Sources {
            rom,
            ..Sources::default()
        },
    );
    std::fs::write(
        std::env::var("SM_SEARCH_FAULT_RECEIPT").unwrap(),
        toml::to_string(&result).unwrap(),
    )
    .unwrap();
    if std::env::var_os("SM_SEARCH_EXPECT_FAULT").is_some() {
        assert!(matches!(
            result.outcome,
            Outcome::Difference {
                cut,
                ..
            } if cut == case.end.cut_inclusive
        ));
    } else {
        assert_eq!(result.outcome, Outcome::Pass);
    }
}

#[test]
#[ignore = "private independently admitted native Touch packet"]
fn native_touch_contract() {
    let packet = PathBuf::from(std::env::var("SM_TOUCH_PACKET").unwrap());
    let rom = PathBuf::from(std::env::var("SM_ROM").unwrap());
    let case = named_case(&packet, "movement-native-enemy-stop-terrain-absence");
    let result = crate::replay::run(
        &case,
        &Sources {
            rom,
            ..Sources::default()
        },
    );
    std::fs::write(
        std::env::var("SM_TOUCH_RECEIPT").unwrap(),
        toml::to_string(&result).unwrap(),
    )
    .unwrap();
    assert_eq!(result.outcome, Outcome::Pass);
    assert_eq!(result.counts.cuts, 1);
    assert_eq!(result.counts.fields, 2);
    assert_eq!(result.counts.null_cuts, 0);
    assert_eq!(result.counts.null_fields, 0);
    assert_eq!(result.counts.restorations, 1);
}
