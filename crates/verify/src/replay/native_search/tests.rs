use super::{Admission, Outcome, Path, PathBuf, load, projection};
use crate::replay::{
    Sources, admission, compare,
    index::{Index, Start},
    readers::ActualReader,
    touched_cells,
};

struct NativePaths {
    packet: PathBuf,
    rom: PathBuf,
}

fn source() -> NativePaths {
    NativePaths {
        packet: PathBuf::from(std::env::var("SM_SEARCH_PACKET").unwrap()),
        rom: PathBuf::from(std::env::var("SM_ROM").unwrap()),
    }
}
fn named_case(
    packet: &Path,
    id: &str,
) -> crate::replay::index::Case<crate::replay::index::Borrowed> {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let case = index
        .cases
        .into_iter()
        .find(|case| case.id.as_str() == id)
        .unwrap();
    crate::replay::index::Case {
        start: with_packet(case.start, packet).expect("native opportunity start"),
        ..case
    }
}
fn with_packet(start: Start, packet: &Path) -> Option<Start> {
    match start {
        Start::NativeOpportunity {
            sha256,
            video_frame,
            source_start_index,
            source_completion_index,
            ..
        } => Some(Start::NativeOpportunity {
            path: packet.to_owned(),
            sha256,
            video_frame,
            source_start_index,
            source_completion_index,
        }),
        Start::PlayedContinuation { .. }
        | Start::NativeSenderOffer { .. }
        | Start::ConstructedSenderOffer { .. }
        | Start::CacheCut { .. }
        | Start::NativeSeed { .. } => None,
    }
}
fn operations() -> crate::replay::index::Operations {
    Index::parse(crate::replay::REPLAY_INDEX_TEXT)
        .unwrap()
        .operations
}

fn native_case(packet: &Path) -> crate::replay::index::Case<crate::replay::index::Borrowed> {
    named_case(packet, "movement-native-occupied-first-search")
}
#[test]
fn native_projection_comes_from_the_case_alone() {
    use crate::replay::index::{Case, Expectations, NativeProjection};
    let case = native_case(Path::new("input"));
    assert_eq!(
        case.validate(&operations()).err(),
        None,
        "case.validate() must be accepted"
    );
    let declared = case.expectations.projection.clone().unwrap();
    let undeclared = Case {
        expectations: Expectations {
            projection: None,
            ..case.expectations.clone()
        },
        ..case.clone()
    };
    assert_eq!(projection(&undeclared), None);
    let escaping = Case {
        expectations: Expectations {
            projection: Some(NativeProjection {
                member: "../inputs/world.bin".to_owned(),
                ..declared
            }),
            ..case.expectations.clone()
        },
        ..case
    };
    assert_eq!(projection(&escaping), None);
}

fn retained(actual: &ActualReader) -> Option<&player::movement::Outcome> {
    let ActualReader::NativeSearch(Some(output)) = actual else {
        return None;
    };
    Some(output)
}
fn copy(packet: &Path, id: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("search-input-contract-{}-{id}", std::process::id()));
    std::fs::create_dir_all(root.join("inputs")).unwrap();
    for file in [
        "packet-pins.txt",
        "input-inventory.toml",
        "inputs/seed.bin",
        "inputs/frame.bin",
        "inputs/world.bin",
    ] {
        let _ = std::fs::copy(packet.join(file), root.join(file)).unwrap();
    }
    root
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_contract() {
    let NativePaths { packet, rom } = source();
    let case = native_case(&packet);
    let result = crate::replay::run(
        &case,
        &operations(),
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
struct FileIntervention {
    case_folder: &'static str,
    fault: CompletionFault,
}

const FILE_INTERVENTIONS: &[FileIntervention; 2] = &[
    FileIntervention {
        case_folder: "complete-missing",
        fault: CompletionFault::Missing,
    },
    FileIntervention {
        case_folder: "complete-altered",
        fault: CompletionFault::Malformed,
    },
];

enum CompletionFault {
    Missing,
    Malformed,
}

fn copy_work_pins(native: &Path, work_root: &Path) {
    for name in [
        "packet-pins.txt",
        "baseline-expected.toml",
        "intervention-expected.toml",
    ] {
        let _ = std::fs::copy(
            native.join("native-search-work-v2").join(name),
            work_root.join(name),
        )
        .unwrap();
    }
}

fn expected_failure(packet: &Path, rom: PathBuf, case_id: &str, complete_name: &str) {
    let case = named_case(packet, case_id);
    let sources = Sources {
        rom,
        native: packet.parent().unwrap().to_owned(),
        ..Sources::default()
    };
    let operations = operations();
    let mut baseline = admission::admit(&case, &operations, &sources).unwrap();
    let _ = baseline.execute(case.end.cut_inclusive).unwrap();
    for FileIntervention {
        case_folder: id,
        fault,
    } in FILE_INTERVENTIONS
    {
        let root = copy(packet, &format!("{case_id}-{id}"));
        let named = named_case(&root, case_id);
        let work_root = root.join("native-search-work-v2");
        std::fs::create_dir_all(&work_root).unwrap();
        copy_work_pins(&sources.native, &work_root);
        let mutation_sources = Sources {
            rom: sources.rom.clone(),
            native: root.clone(),
            ..Sources::default()
        };
        let path = work_root.join(complete_name);
        match fault {
            CompletionFault::Missing => std::fs::remove_file(path).unwrap(),
            CompletionFault::Malformed => std::fs::write(path, "format = 0\n").unwrap(),
        }
        let mut admitted = admission::admit(&named, &operations, &mutation_sources).unwrap();
        let failure = admitted.execute(named.end.cut_inclusive).err().unwrap();
        check_retained(&failure, &admitted, &baseline, named.end.cut_inclusive);
        std::fs::remove_dir_all(root).unwrap();
    }
}
fn without_detail(outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Difference { cut, .. } => Outcome::Difference {
            cut,
            field: String::new(),
        },
        Outcome::Unsupported { cut, .. } => Outcome::Unsupported {
            cut,
            dependency: String::new(),
        },
        Outcome::DataFailure { cut, .. } => Outcome::DataFailure {
            cut,
            source: String::new(),
        },
        Outcome::Pass | Outcome::CheckpointFailure { .. } => outcome,
    }
}
fn check_retained(
    failure: &Outcome,
    admitted: &crate::replay::readers::AdmittedCase,
    baseline: &crate::replay::readers::AdmittedCase,
    end: u64,
) {
    assert_eq!(
        without_detail(failure.clone()),
        Outcome::DataFailure {
            cut: Some(end),
            source: String::new(),
        }
    );
    assert_eq!(
        admitted.production, baseline.production,
        "complete native production equality"
    );
    assert_eq!(
        retained(&admitted.actual),
        retained(&baseline.actual),
        "complete native output equality"
    );
    assert_ne!(retained(&admitted.actual), None);
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_expected_failure_preserves_complete_executed_state_and_output() {
    let NativePaths { packet, rom } = source();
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
    let NativePaths { packet, rom } = source();
    for id in ["missing-input", "corrupt-input", "incompatible-admission"] {
        let root = copy(&packet, id);
        match id {
            "missing-input" => {
                std::fs::remove_file(root.join("inputs/world.bin")).unwrap();
            }
            "corrupt-input" => {
                let path = root.join("inputs/frame.bin");
                let bytes = std::fs::read(&path).unwrap();
                let (first, rest) = bytes.split_first().unwrap();
                std::fs::write(path, [[first ^ 1].as_slice(), rest].concat()).unwrap();
            }
            _ => {
                std::fs::write(root.join("packet-pins.txt"), "invalid\n").unwrap();
            }
        }
        let refused = load(
            &native_case(&root),
            &Sources {
                rom: rom.clone(),
                ..Sources::default()
            },
        )
        .err();
        assert_eq!(
            refused.map(without_detail),
            Some(Outcome::DataFailure {
                cut: None,
                source: String::new(),
            })
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
fn open_air() -> game::production::world::MovementWorld {
    let air = data::level::cell::room_cell(data::level::Block::default(), None).unwrap();
    game::production::world::MovementWorld::new(
        tilemap::RoomCells::new(1, Vec::from([air])).unwrap(),
        tilemap::RoomContent::default(),
        Vec::new(),
    )
    .unwrap()
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_actual_query_refusal_retains_complete_state_and_output() {
    let NativePaths { packet, rom } = source();
    let case = native_case(&packet);
    let Admission { input: inputs, .. } = load(
        &case,
        &Sources {
            rom,
            ..Sources::default()
        },
    )
    .unwrap();
    let mut production =
        super::super::admission::admit_movement(inputs.seed, inputs.content.movement.clone())
            .unwrap();
    let output = inputs
        .advance(&mut production, case.end.cut_inclusive)
        .unwrap();
    let before = production.clone();
    let failure = inputs
        .in_world(open_air())
        .advance(&mut production, case.end.cut_inclusive);
    let retained = Some(failure.as_ref().unwrap_or(&output).clone());
    assert_eq!(
        failure.err().map(without_detail),
        Some(Outcome::Unsupported {
            cut: Some(case.end.cut_inclusive),
            dependency: String::new(),
        })
    );
    assert_eq!(
        production, before,
        "atomic complete native production retention"
    );
    assert_eq!(
        retained,
        Some(output),
        "atomic complete native output retention"
    );
}
#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_null_and_one_cell_omission_are_distinct() {
    let NativePaths { packet, rom } = source();
    let case = native_case(&packet);
    let mut admitted = admission::admit(
        &case,
        &operations(),
        &Sources {
            rom,
            ..Sources::default()
        },
    )
    .unwrap();
    let _ = admitted.execute(case.end.cut_inclusive).unwrap();
    let expected = admitted
        .expected
        .read(&admitted.inputs, case.end.cut_inclusive)
        .unwrap()
        .fields;
    assert_eq!(
        compare::compare(&expected, &touched_cells::initial().unwrap()).err(),
        Some(compare::CompareFault::Difference(
            "movement.reached.complete.count".into()
        ))
    );
    let vanilla = retained(&admitted.actual).unwrap();
    let mut omitted = vanilla.clone();
    assert_ne!(vanilla.inside.len(), 0);
    assert_eq!(omitted.inside.pop().as_ref(), vanilla.inside.last());
    assert_eq!(
        compare::compare(&expected, &touched_cells::actual(&omitted).unwrap()).err(),
        Some(compare::CompareFault::Difference(
            "movement.inside.count".into()
        ))
    );
    omitted.inside.clone_from(&vanilla.inside);
    assert_eq!(
        &omitted, vanilla,
        "cell-only fault preserves remaining complete native output"
    );
}

#[test]
#[ignore = "private independently pinned native search packet"]
fn native_search_production_fault_receipt() {
    let NativePaths { packet, rom } = source();
    let case = native_case(&packet);
    let result = crate::replay::run(
        &case,
        &operations(),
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
    match std::env::var_os("SM_SEARCH_EXPECT_FAULT") {
        Some(_) => assert_eq!(
            without_detail(result.outcome),
            Outcome::Difference {
                cut: case.end.cut_inclusive,
                field: String::new(),
            }
        ),
        None => assert_eq!(result.outcome, Outcome::Pass),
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
        &operations(),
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
