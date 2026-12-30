use crate::replay::index::{Borrowed, Index, SenderOfferControl, Start};
use crate::replay::{Sources, admission, data_failure, result::Outcome};
use std::ops::BitXorAssign;

#[test]
#[ignore = "uses the pinned landing row and ROM"]
fn a_single_floor_opportunity_restores_from_its_predecessor() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let floor = index
        .cases
        .into_iter()
        .find(|case| case.expectations.outputs == [super::super::movement::LANDING_FLOOR])
        .unwrap();
    let mut case = super::Case {
        id: crate::replay::index::CaseId("reissued-floor".into()),
        ..floor
    };
    let sources = Sources {
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        cache: std::env::var_os("SM_CACHE").unwrap().into(),
        lock: std::env::var_os("SM_LOCK").unwrap().into(),
        ..Sources::default()
    };
    let admitted = admission::admit(&case, &index.operations, &sources).unwrap();
    let checkpoint = |sample: &super::Case<Borrowed>| {
        super::origin_checkpoint(
            sample,
            &admitted.inputs,
            &admitted.production,
            &admitted.actual,
        )
        .unwrap()
        .map(|checkpoint| checkpoint.cut)
    };
    assert_eq!(checkpoint(&case), Some(case.cache_window().unwrap().origin));
    case.expectations.outputs.clear();
    assert_eq!(checkpoint(&case), None);
}

#[test]
fn an_early_difference_keeps_the_matching_prefix_digest() {
    let case = without_checkpoints("sender-offer/ordered-pair");
    let sources = Sources::default();
    let operations = operations();
    let complete = crate::replay::run(&case, &operations, &sources);
    assert_eq!(complete.outcome, Outcome::Pass);

    let baseline = case.clone();
    let two_cuts = super::Case {
        end: crate::replay::index::End { cut_inclusive: 1 },
        ..baseline
    };
    let control = case.sender_control().expect("sender offer control");
    let changed = with_control(
        &case,
        SenderOfferControl {
            allowance: sound::CueAllowance::Nine,
            ..control.clone()
        },
    );
    let mut admitted = admission::admit(&changed, &operations, &sources).unwrap();
    admitted.schedule.push(1);
    let mut partial = super::Receipt::default();

    assert_eq!(
        super::run(&two_cuts, admitted, &mut partial),
        Err(Outcome::Difference {
            cut: 1,
            field: "sender.queue".to_owned(),
        }),
    );
    assert_eq!(partial.counts, complete.counts);
    assert_eq!(partial.digest(), complete.observation_sha256);
}

fn operations() -> crate::replay::index::Operations {
    Index::parse(crate::replay::REPLAY_INDEX_TEXT)
        .unwrap()
        .operations
}

fn without_checkpoints(id: &str) -> super::Case<Borrowed> {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let indexed = index
        .cases
        .into_iter()
        .find(|case| case.id.as_str() == id)
        .unwrap();
    super::Case {
        checkpoints: super::Checkpoints::Omitted,
        ..indexed
    }
}

fn with_control(
    case: &super::Case<Borrowed>,
    control: SenderOfferControl,
) -> super::Case<Borrowed> {
    super::Case {
        start: Start::ConstructedSenderOffer { control },
        ..case.clone()
    }
}

fn executed_checkpoint(
    admitted: &mut crate::replay::readers::AdmittedCase,
    cut: u64,
) -> super::CutCheckpoint {
    let _ = admitted.execute(cut).unwrap();
    super::capture_checkpoint(&admitted.production, &admitted.actual, cut).unwrap()
}

#[test]
fn a_divergent_checkpoint_runs_its_own_suffix_in_capture_order() {
    use super::{capture_checkpoint, verify_checkpoints};
    use crate::replay::readers::ActualReader;

    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let find = |name| {
        index
            .cases
            .iter()
            .find(|case| case.id.as_str() == name)
            .unwrap()
    };
    let case = find("sender-offer/ordered-pair");
    let sources = Sources::default();
    let mut admitted = admission::admit(case, &index.operations, &sources).unwrap();
    let control = case.sender_control().expect("sender offer control");
    let other = with_control(case, without_first_cue(control));
    let alternative = admission::admit(&other, &index.operations, &sources).unwrap();
    let checkpoints = [0, 1, 2].map(|cut| executed_checkpoint(&mut admitted, cut));
    let mut proof = super::ScheduledReplay {
        schedule: Vec::from([0, 1, 2]),
        ..super::ScheduledReplay::from_admission(admitted)
    };
    let mut result = super::Receipt::default();
    verify_checkpoints(&mut proof, &checkpoints, None, &mut result).unwrap();
    assert_eq!(result.counts.restorations, 3);
    let [first, second, last] = &checkpoints;
    let saved = second.saved.clone();
    for middle in [
        capture_checkpoint(&alternative.production, &proof.actual, 1).unwrap(),
        super::CutCheckpoint {
            cut: 1,
            saved,
            actual: ActualReader::SenderOffer(sound::SoundGroup::Action, None),
        },
    ] {
        let divergent = [first.clone(), middle, last.clone()];
        check_divergent(&mut proof, &divergent);
    }
}

fn without_first_cue(control: &SenderOfferControl) -> SenderOfferControl {
    SenderOfferControl {
        seed: sound::CueQueue::try_from(
            control
                .seed
                .cues()
                .iter()
                .skip(1)
                .copied()
                .collect::<std::collections::VecDeque<sound::CueId>>(),
        )
        .unwrap(),
        ..control.clone()
    }
}

fn check_divergent(proof: &mut super::ScheduledReplay, divergent: &[super::CutCheckpoint]) {
    let mut fresh = super::Receipt::default();
    assert_eq!(
        super::verify_checkpoints(proof, divergent, None, &mut fresh),
        Err(Outcome::Difference {
            cut: 2,
            field: "sender.queue".to_owned()
        })
    );
    assert_eq!(fresh.counts.restorations, 1);
}

fn native_control_case() -> super::Case<Borrowed> {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let indexed_case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "audio/native-control")
        .unwrap()
        .clone();
    let end = crate::replay::index::End { cut_inclusive: 1 };
    super::Case {
        end,
        checkpoints: super::Checkpoints::Omitted,
        ..indexed_case
    }
}

fn native_control_sources() -> Sources {
    Sources {
        native: std::env::var_os("SM_AUDIO_NATIVE").unwrap().into(),
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        ..Sources::default()
    }
}

#[test]
#[ignore = "private pinned native capture"]
fn native_expected_mutation_cannot_change_carried_production() {
    let case = native_control_case();
    let sources = native_control_sources();
    let operations = operations();
    let mut reference = admission::admit(&case, &operations, &sources).unwrap();
    let mut altered = admission::admit(&case, &operations, &sources).unwrap();
    for admitted in [&mut reference, &mut altered] {
        let _ = admitted.execute(0).unwrap();
    }
    let tape = altered
        .expected
        .audio_mut()
        .expect("expected the Audio reader before corrupting the observation");
    let observed = tape
        .cuts
        .iter_mut()
        .find(|cut| cut.number == 1)
        .unwrap()
        .value
        .fields
        .first_mut()
        .unwrap();
    observed.bytes.first_mut().expect("a byte").bitxor_assign(1);
    let field = observed.field.clone();
    let _ = reference.execute(1).unwrap();
    assert_eq!(
        altered.execute(1).err(),
        Some(Outcome::Difference { cut: 1, field })
    );
    assert_eq!(altered.production.state(), reference.production.state());
    let audio_tape = altered
        .expected
        .audio_mut()
        .expect("expected the Audio reader before removing the cut");
    audio_tape.cuts.retain(|cut| cut.number != 1);
    assert_eq!(
        altered.expected.read(&altered.inputs, 1).err(),
        Some(data_failure(Some(1), "missing native expected cut"))
    );
}
