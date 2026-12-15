use std::{env, path::PathBuf};

use super::*;
use crate::replay::{index::Index, runner};

fn fixture() -> (Case, AdmittedCase) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let index = Index::read(&root.join("scenarios/replay/index.toml")).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "health/ceres-tail-drawing-gauge")
        .unwrap();
    let sources = Sources {
        rom: PathBuf::from(env::var_os("SM_ROM").unwrap()),
        native: PathBuf::from(env::var_os("SM_AUDIO_NATIVE").unwrap()),
        ..Sources::default()
    };
    (case.clone(), admit(case, &sources).unwrap())
}

fn restored(at: &Production, content: &ProductionContent, rules: &ProductionRules) -> Production {
    let saved = at.save().unwrap();
    let restored = Production::restore(&saved, content.clone(), rules.clone()).unwrap();
    assert!(restored.eq(at));
    assert!(restored.save().unwrap().eq(&saved));
    restored
}

#[test]
#[ignore = "uses the authenticated Health and HUD tail fixture"]
fn every_health_tail_frame_restores_exactly() {
    let AdmittedCase {
        production,
        content,
        rules,
        inputs: InputReader::HealthTail(inputs),
        schedule,
        ..
    } = fixture().1
    else {
        panic!("scoped Health input provider");
    };
    let mut other_origin = content.clone();
    let ProductionContent::HealthTail(contents) = &mut other_origin else {
        panic!("scoped Health content");
    };
    contents.origin_identity[0] ^= 1;
    assert!(matches!(
        Production::restore(&production.save().unwrap(), other_origin, rules.clone()),
        Err(game::production::AdmissionFault::ContentChanged)
    ));
    let mut direct = production;
    for cut in schedule {
        let mut resumed = restored(&direct, &content, &rules);
        let expected = inputs.advance(&mut direct, cut).unwrap();
        assert!(inputs.advance(&mut resumed, cut).unwrap().eq(&expected));
        assert!(resumed.eq(&direct));
    }
}

#[test]
#[ignore = "uses the authenticated carried hit as origin of a constructed duplicate"]
fn constructed_protected_duplicate_preserves_complete_carried_health() {
    let AdmittedCase {
        mut production,
        inputs: InputReader::HealthTail(inputs),
        schedule,
        ..
    } = fixture().1
    else {
        panic!("scoped Health input provider");
    };
    let [hit_cut, protected_cut] = schedule.try_into().unwrap();
    inputs.advance(&mut production, hit_cut).unwrap();
    assert!(owner(&production).unwrap().health().protection != ProtectionFrames::ZERO);
    let [hit, quiet] = inputs.frames.as_slice() else {
        panic!("native scope schedule");
    };
    let Impact::EligibleHit { .. } = hit.tail else {
        panic!("the native hit");
    };
    let mut duplicate = production.clone();
    let native = advance(&mut production, protected_cut, quiet).unwrap();
    let repeated = Frame {
        tail: hit.tail,
        ..*quiet
    };
    let protected = advance(&mut duplicate, protected_cut, &repeated).unwrap();
    assert!(protected.eq(&native));
    assert!(duplicate.eq(&production));
    assert_eq!(native.warning_sound, player::health::WarningSound::None);
}

#[test]
#[ignore = "uses authenticated Health and HUD tail inputs"]
fn dormant_off_map_inputs_preserve_the_native_gauge_and_map() {
    let (
        case,
        AdmittedCase {
            mut production,
            content,
            rules,
            inputs: InputReader::HealthTail(mut inputs),
            schedule,
            mut expected,
            mut actual,
            ..
        },
    ) = fixture()
    else {
        panic!("scoped Health input provider");
    };
    let mut direct = production.clone();
    let mut direct_actual = actual.clone();
    let mut native_inputs = InputReader::HealthTail(inputs.clone());
    let original = owner(&production).unwrap();
    let mut powered_on_hud = original.hud().clone();
    powered_on_hud.mini_map = ::hud::MiniMapPower::On;
    let mut other_content = content;
    let ProductionContent::HealthTail(contents) = &mut other_content else {
        panic!("scoped Health content");
    };
    contents.origin_identity[0] ^= 1;
    let mut powered_on = Production::admit(
        ProductionSeed::HealthTail(Box::new(State::new(
            contents.origin_identity,
            original.health(),
            powered_on_hud,
            original.drawn_energy(),
        ))),
        other_content,
        rules,
    )
    .unwrap();
    let before = powered_on.clone();
    assert!(matches!(
        inputs.advance(&mut powered_on, schedule[0]),
        Err(Outcome::Unsupported { .. })
    ));
    assert!(powered_on.eq(&before));

    for frame in &mut inputs.frames {
        let map = &mut frame.hud.mini_map;
        map.position = types::Pair {
            x: u16::MAX,
            y: u16::MAX,
        };
        map.room.cell = types::Pair { x: 55, y: 22 };
        map.room.blocks = types::Pair { x: 1, y: 1 };
        map.map_collected = match map.map_collected {
            ::hud::AreaMap::Collected => ::hud::AreaMap::Uncollected,
            ::hud::AreaMap::Uncollected => ::hud::AreaMap::Collected,
        };
    }
    let mut dormant_inputs = InputReader::HealthTail(inputs);
    for cut in schedule {
        runner::CutReader {
            case: &case,
            inputs: &mut native_inputs,
            expected: &mut expected,
        }
        .execute(&mut direct, &mut direct_actual, cut)
        .unwrap();
        runner::CutReader {
            case: &case,
            inputs: &mut dormant_inputs,
            expected: &mut expected,
        }
        .execute(&mut production, &mut actual, cut)
        .unwrap();
        assert!(production.eq(&direct));
    }
}

#[test]
#[ignore = "uses authenticated HUD content and a constructed stale gauge"]
fn equal_energy_preserves_the_stale_gauge() {
    let AdmittedCase {
        mut production,
        mut content,
        rules,
        inputs: InputReader::HealthTail(inputs),
        schedule,
        ..
    } = fixture().1
    else {
        panic!("scoped Health input provider");
    };
    let [hit_cut, protected_cut] = schedule.try_into().unwrap();
    let mut stale_hud = owner(&production).unwrap().hud().clone();
    let stale_words = observations::gauge_words(&stale_hud).unwrap();
    inputs.advance(&mut production, hit_cut).unwrap();
    let current = owner(&production).unwrap();
    assert!(!stale_words.eq(&observations::gauge_words(current.hud()).unwrap()));
    stale_hud.shown.energy = current.health().energy.whole.get();

    let ProductionContent::HealthTail(scoped) = &mut content else {
        panic!("scoped Health content");
    };
    scoped.origin_identity[0] ^= 1;
    let state = State::new(
        scoped.origin_identity,
        current.health(),
        stale_hud,
        current.drawn_energy(),
    );
    let mut constructed =
        Production::admit(ProductionSeed::HealthTail(Box::new(state)), content, rules).unwrap();
    let [_, quiet] = inputs.frames[..] else {
        panic!("native scope schedule");
    };
    let output = advance(
        &mut constructed,
        protected_cut,
        &Frame { played: 0, ..quiet },
    )
    .unwrap();
    assert!(!output.gauge_redrawn);
    assert!(
        observations::gauge_words(owner(&constructed).unwrap().hud())
            .unwrap()
            .eq(&stale_words)
    );
}
