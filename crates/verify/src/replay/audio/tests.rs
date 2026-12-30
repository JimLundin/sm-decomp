use super::{AdmissionError, NativeAudioArm, ProviderFault, ReplayContract, load};
use crate::replay::index::{Case, Index, Start};
use crate::replay::result::Counts;
use crate::replay::{Sources, data_failure, run};

const INDEX: &str = include_str!("../../../../../scenarios/replay/index.toml");

fn audio_case(index: &Index, row: &str) -> Case {
    index
        .cases
        .iter()
        .find(|case| case.row == row)
        .unwrap()
        .clone()
}

fn capture_sources() -> Sources {
    Sources {
        native: std::env::var_os("SM_AUDIO_NATIVE").unwrap().into(),
        ..Sources::default()
    }
}

#[test]
fn native_audio_declaration_refuses_an_unknown_arm() {
    for row in ["native-expiry", ""] {
        let unknown = INDEX.replace("row = \"native-expire\"", &format!("row = \"{row}\""));
        assert_ne!(
            Index::parse(&unknown).err(),
            None,
            "Index::parse(&unknown) must be refused"
        );
    }
}

#[test]
#[ignore = "requires the pinned native captures"]
fn swapped_authenticated_audio_arms_fail_before_comparison() {
    let index = Index::parse(INDEX).unwrap();
    let control = audio_case(&index, "native-control");
    let expiry = audio_case(&index, "native-expire");
    let sources = capture_sources();
    for (source, other) in [(&control, &expiry), (&expiry, &control)] {
        let mut case = source.clone();
        case.start.clone_from(&other.start);
        let result = run(&case, &index.operations, &sources);
        assert_eq!(
            result.outcome,
            data_failure(None, "opening Ceres audio origin arm")
        );
        assert_eq!(result.counts, Counts::default());
    }
}

#[test]
#[ignore = "requires the pinned native captures"]
fn pinned_audio_tape_must_have_the_declared_extent() {
    let index = Index::parse(INDEX).unwrap();
    let sources = capture_sources();
    for (row, wrong_arm) in [
        ("native-control", NativeAudioArm::Expiry),
        ("native-expire", NativeAudioArm::Control),
    ] {
        let case = audio_case(&index, row);
        let Start::NativeSeed { path, sha256 } = &case.start else {
            panic!("native audio seed");
        };
        let ReplayContract { packet, .. } = case.audio_declaration().unwrap();
        assert_eq!(
            load(
                &sources.native.join(path),
                sha256,
                64,
                ReplayContract {
                    packet,
                    arm: wrong_arm
                }
            )
            .err(),
            Some(ProviderFault::Admission(AdmissionError::CaptureExtent))
        );
    }
}

#[test]
#[ignore = "requires the pinned native captures"]
fn expiry_arm_cannot_step_across_the_intervention() {
    use crate::replay::index::End;

    let index = Index::parse(INDEX).unwrap();
    let indexed_expiry = audio_case(&index, "native-expire");
    let expiry = Case {
        end: End { cut_inclusive: 65 },
        ..indexed_expiry
    };
    let result = run(&expiry, &index.operations, &capture_sources());
    assert_eq!(
        result.outcome,
        data_failure(
            None,
            "expiry ends before the external repeat-count intervention"
        )
    );
    assert_eq!(result.counts, Counts::default());
}
