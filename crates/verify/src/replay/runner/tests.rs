use super::CutReader;
use crate::replay::{
    Sources, admission, data_failure, discovery, index::Index, readers::ExpectedReader,
    result::Outcome,
};
use game::production::played::discovery::{Discovery, Frame};

#[test]
#[ignore = "uses the pinned landing row and ROM"]
fn a_single_floor_opportunity_restores_from_its_predecessor() {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .into_iter()
        .find(|case| case.expectations.outputs == [super::super::movement::LANDING_FLOOR])
        .unwrap();
    case.id.0 = "reissued-floor".into();
    let sources = Sources {
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        cache: std::env::var_os("SM_CACHE").unwrap().into(),
        lock: std::env::var_os("SM_LOCK").unwrap().into(),
        ..Sources::default()
    };
    let admitted = admission::admit(&case, &sources).unwrap();
    let checkpoint = |case: &super::Case| {
        super::origin_checkpoint(
            case,
            &admitted.inputs,
            &admitted.production,
            &admitted.actual,
        )
        .unwrap()
        .map(|(cut, _, _)| cut)
    };
    assert_eq!(checkpoint(&case), Some(case.cache_window().unwrap().origin));
    case.expectations.outputs.clear();
    assert_eq!(checkpoint(&case), None);
}

#[test]
fn an_early_difference_keeps_the_matching_prefix_digest() {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "sender-offer/ordered-pair")
        .unwrap()
        .clone();
    case.checkpoints = super::Checkpoints::Omitted;
    let sources = Sources::default();
    let complete = crate::replay::run(&case, &sources);
    assert!(complete.passed());

    let mut two_cuts = case.clone();
    two_cuts.end.cut_inclusive = 1;
    let mut admitted = admission::admit(&case, &sources).unwrap();
    let super::InputReader::SenderOffer(offers) = &mut admitted.inputs else {
        panic!("sender offer input");
    };
    for offer in offers {
        offer.allowance = sound::audio::CueAllowance::Nine;
    }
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

#[test]
fn a_divergent_checkpoint_runs_its_own_suffix_in_capture_order() {
    use super::{CheckpointProof, CutReader, capture_checkpoint, verify_checkpoints};
    use crate::replay::readers::ActualReader;
    use crate::replay::result::Counts;

    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let find = |name| index.cases.iter().find(|case| case.id.0 == name).unwrap();
    let case = find("sender-offer/ordered-pair");
    let sources = Sources::default();
    let mut admitted = admission::admit(case, &sources).unwrap();
    let other = admission::admit(find("sender-offer/deny-smaller-limit"), &sources).unwrap();
    let mut reader = CutReader {
        case,
        inputs: &mut admitted.inputs,
        expected: &mut admitted.expected,
    };
    let mut checkpoints = Vec::new();
    for cut in 0..3 {
        reader
            .execute(&mut admitted.production, &mut admitted.actual, cut)
            .unwrap();
        checkpoints.push(capture_checkpoint(&admitted.production, &admitted.actual, cut).unwrap());
    }
    let mut proof = CheckpointProof {
        reader: &mut reader,
        production: &admitted.production,
        actual: &admitted.actual,
        schedule: &[0, 1, 2],
    };
    let mut result = super::Receipt::default();
    verify_checkpoints(&mut proof, &checkpoints, None, &mut result).unwrap();
    assert_eq!(result.counts.restorations, 3);
    let original = checkpoints[1].clone();
    for middle in [
        capture_checkpoint(&other.production, &admitted.actual, 1).unwrap(),
        (
            1,
            original.1,
            ActualReader::SenderOffer(sound::SoundGroup::Action),
        ),
    ] {
        checkpoints[1] = middle;
        result.counts = Counts::default();
        assert_eq!(
            verify_checkpoints(&mut proof, &checkpoints, None, &mut result),
            Err(Outcome::Difference {
                cut: 2,
                field: "sender.queue".to_owned()
            })
        );
        assert_eq!(result.counts.restorations, 1);
    }
}

#[test]
#[ignore = "private pinned native capture"]
fn native_expected_mutation_cannot_change_carried_production() {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "audio/native-control")
        .unwrap()
        .clone();
    case.end.cut_inclusive = 1;
    case.checkpoints = super::Checkpoints::Omitted;
    let sources = Sources {
        native: std::env::var_os("SM_AUDIO_NATIVE").unwrap().into(),
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        ..Sources::default()
    };
    let mut reference = admission::admit(&case, &sources).unwrap();
    let mut altered = admission::admit(&case, &sources).unwrap();
    for admitted in [&mut reference, &mut altered] {
        CutReader {
            case: &case,
            inputs: &mut admitted.inputs,
            expected: &mut admitted.expected,
        }
        .execute(&mut admitted.production, &mut admitted.actual, 0)
        .unwrap();
    }
    let ExpectedReader::Audio(tape) = &mut altered.expected else {
        panic!()
    };
    let observed = tape
        .cuts
        .iter_mut()
        .find(|(cut, _)| *cut == 1)
        .unwrap()
        .1
        .fields
        .first_mut()
        .unwrap();
    observed.bytes[0] ^= 1;
    let field = observed.field.clone();
    CutReader {
        case: &case,
        inputs: &mut reference.inputs,
        expected: &mut reference.expected,
    }
    .execute(&mut reference.production, &mut reference.actual, 1)
    .unwrap();
    assert!(
        matches!(CutReader {case: &case, inputs: &mut altered.inputs, expected: &mut altered.expected}.execute(&mut altered.production, &mut altered.actual, 1),
        Err(Outcome::Difference { cut: 1, field: actual }) if actual == field)
    );
    assert!(altered.production.state().eq(reference.production.state()));
    let ExpectedReader::Audio(tape) = &mut altered.expected else {
        panic!()
    };
    tape.cuts.retain(|(cut, _)| *cut != 1);
    assert!(matches!(
        altered.expected.read(&case, 1),
        Err(Outcome::DataFailure { cut: Some(1), .. })
    ));
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Hatches {
    shell: scenes::discovery::scene::SpriteRef,
    sound: scenes::discovery::scene::SoundOffer,
    baby: scenes::discovery::scene::PictureShow,
    quick: scenes::discovery::scene::PictureShow,
    slow: scenes::discovery::scene::PictureShow,
}

impl Hatches {
    fn scene(&self, hatch: scenes::discovery::scene::PictureShow) -> Discovery {
        use data::assets::discovery::Scene;
        use data::spritemap::{Spritemap, SpritemapEntry};
        use scenes::discovery::scene::{DiscoveryScene, ShellPictures};
        use scenes::discovery::state::Coord;
        use types::Pair;
        use types::program::{Program, Step};

        Discovery::new(Scene {
            drawings: vec![Spritemap {
                entries: vec![SpritemapEntry::default()],
            }],
            content: DiscoveryScene {
                home: Pair {
                    x: Coord(0),
                    y: Coord(0),
                },
                shell: ShellPictures {
                    closed: self.shell,
                    hatch,
                    spent: self.shell,
                    scatter_at: 3,
                    release_at: 3,
                },
                baby: self.baby.clone(),
                fragments: Vec::new(),
                droplets: Vec::new(),
                splash: Program(vec![Step::End]),
                hatch_sound: self.sound,
                cry_sound: self.sound,
            },
        })
        .unwrap()
    }
}

fn hatch_observations(egg: &[u8], page_three: bool) -> super::ExpectedCut {
    use crate::replay::{compare::Observation, readers::FieldRole};
    super::ExpectedCut::select(
        vec![
            Observation {
                field: "discovery.egg".into(),
                bytes: egg.to_vec(),
            },
            Observation {
                field: "discovery.page-three".into(),
                bytes: vec![u8::from(page_three)],
            },
        ],
        |field| match field {
            "discovery.egg" => Some(FieldRole::Semantic),
            "discovery.page-three" => Some(FieldRole::Output),
            _ => None,
        },
    )
}

fn replay_authored_hatch(
    case: &super::Case,
    scene: Discovery,
    inputs: Vec<Frame>,
    expected: Vec<super::ExpectedCut>,
) -> Result<super::Receipt, Outcome> {
    let input_count = inputs.len();
    let expected_count = expected.len();
    let admitted = discovery::admit_cuts(scene, case.cache_window()?.cuts, inputs, expected)?;
    let mut receipt = super::Receipt::default();
    super::run(case, admitted, &mut receipt)?;
    for (count, source) in [
        (input_count, "surplus authored hatch input"),
        (expected_count, "surplus authored hatch observation"),
    ] {
        if count > receipt.counts.cuts {
            return Err(data_failure(case.end.cut_inclusive.checked_add(1), source));
        }
    }
    Ok(receipt)
}

#[test]
fn authored_hatches_share_production_admission_and_replay() {
    use game::production::played::discovery::{CutEnd, DiscoveryRequest, RoomView};
    use types::Pair;

    let scenes: Hatches = toml::from_str(include_str!(
        "../../../../../scenarios/replay/fixture_hatch.toml"
    ))
    .unwrap();
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .into_iter()
        .find(|case| case.id.0 == "discovery/egg-to-page-three")
        .unwrap();
    case.id.0 = "authored-hatch".into();
    case.start = crate::replay::index::Start::CacheCut { frame: 0 };
    let frame = |cut| {
        let (request, x) = if cut == 1 {
            (Some(DiscoveryRequest::StartDiscovery), 200)
        } else {
            (None, 100)
        };
        Frame {
            cut: CutEnd::Finished,
            request,
            room: RoomView {
                centre: Pair { x, y: 0 },
                scroll: Pair { x: 0, y: 0 },
            },
        }
    };
    let quick = vec![
        hatch_observations(&[1], false),
        hatch_observations(&[2, 0, 0], false),
        hatch_observations(&[3], true),
    ];
    let slow = vec![
        hatch_observations(&[1], false),
        hatch_observations(&[2, 0, 0], false),
        hatch_observations(&[2, 1, 0], false),
        hatch_observations(&[3], true),
    ];
    for (name, clip, last, expected) in [
        ("quick", scenes.quick.clone(), 3, quick),
        ("slow", scenes.slow.clone(), 4, slow),
    ] {
        case.end.cut_inclusive = last;
        let cuts = case.cache_window().unwrap().cuts;
        let inputs: Vec<_> = cuts.map(frame).collect();
        let run = |inputs, expected| {
            replay_authored_hatch(&case, scenes.scene(clip.clone()), inputs, expected)
        };
        let receipt = run(inputs.clone(), expected.clone())
            .unwrap_or_else(|outcome| panic!("{name} hatch failed: {outcome:?}"));
        let count = usize::try_from(last).unwrap();
        assert_eq!(receipt.counts.cuts, count);
        assert_eq!(receipt.counts.fields, count);
        assert_eq!(receipt.counts.outputs, count);
        assert_eq!(receipt.counts.restorations, count);

        let check_error = |inputs, expected, cut, source| {
            assert_eq!(
                run(inputs, expected).err(),
                Some(data_failure(Some(cut), source)),
                "{name} hatch at cut {cut}"
            );
        };
        let surplus = last + 1;
        let mut surplus_inputs = inputs.clone();
        surplus_inputs.push(frame(surplus));
        let mut surplus_expected = expected.clone();
        surplus_expected.push(hatch_observations(&[3], false));
        check_error(
            surplus_inputs.clone(),
            expected.clone(),
            surplus,
            "surplus authored hatch input",
        );
        check_error(
            inputs.clone(),
            surplus_expected.clone(),
            surplus,
            "surplus authored hatch observation",
        );
        check_error(
            inputs[..count - 1].to_vec(),
            surplus_expected,
            last,
            "cut outside recorded tape",
        );
        check_error(
            surplus_inputs,
            expected[..count - 1].to_vec(),
            last,
            "cut outside recorded tape",
        );
    }
}
