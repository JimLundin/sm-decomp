use std::env;
use std::path::{Path, PathBuf};

use player::health::{HealthRules, Impact, ProtectionFrames};

use super::{Expected, decode, hud_inputs, observations::gauge_words};
use crate::lock::Sha256;
use crate::replay::{data_failure, hud, index::FixtureFile, index::Window, result::Outcome};
use serde::Deserialize;
use types::WholeEnergy;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfferSource {
    format: String,
    initial_cut: u64,
    row: String,
    opportunity: Vec<OfferAtCut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfferAtCut {
    end_cut: u64,
    actor_protection_access: ProtectionAccess,
    delivery: Option<Delivery>,
}

#[derive(Deserialize)]
enum ProtectionAccess {
    ReadCurrent,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    damage_whole: u16,
}

fn ingress(offer: &OfferAtCut) -> Result<Impact, Outcome> {
    let ProtectionAccess::ReadCurrent = offer.actor_protection_access;
    let Some(&Delivery { damage_whole }) = offer.delivery.as_ref() else {
        return Ok(Impact::Absent);
    };
    let worth = WholeEnergy::new(damage_whole)
        .ok_or_else(|| data_failure(Some(offer.end_cut), "Health tail delivery"))?;
    Ok(Impact::EligibleHit { worth })
}

const ROW: &str = "chain-any-0006-E0B5";
const ORIGIN: u64 = 992;
const ORIGIN_RECORD: &str = "ceres-tail-origin-v1/cut-992.record";
const ORIGIN_PIN: &str = "1b7749d7d24da3d3fd76b1b25605a54acfa0e8bf9207ac72d9dd3e3e6752dae5";
const OFFER_FILE: &str = "ceres-tail-offer-v1/actor-offer.toml";
const OFFER_PIN: &str = "23b8deabfaa84f7129bf4f46b36f1027c53a3e067b9d2115a12b8e476b7e568c";
const HUD_FILE: &str = "ceres-health-hud-operands-v1/hud-operands.toml";
const HUD_PIN: &str = "88c8733867bde4f0836a9217836695ea15abb0a03dcbb7d98e3ad3073f8717f0";

fn file(path: &str, sha256: &str) -> FixtureFile {
    FixtureFile {
        path: path.to_owned(),
        sha256: sha256.to_owned(),
    }
}

fn native() -> PathBuf {
    env::var_os("SM_AUDIO_NATIVE").unwrap().into()
}

fn origin(native: &Path) -> oracle_record::FrameRecord {
    let bytes = std::fs::read(native.join(ORIGIN_RECORD)).unwrap();
    assert_eq!(Sha256::of(&bytes).to_string(), ORIGIN_PIN);
    oracle_record::lsnes::read(&bytes).unwrap()
}

fn impact(native: &Path) -> Impact {
    let source: OfferSource = file(OFFER_FILE, OFFER_PIN).read(native).unwrap();
    assert_eq!(source.initial_cut, ORIGIN);
    assert_eq!(source.format, "ceres-tail-offer-v1");
    assert_eq!(source.row, ROW);
    let [offer, quiet] = source
        .opportunity
        .as_array::<2>()
        .expect("two actor opportunities");
    assert_ne!(offer.delivery, None, "the offer must deliver");
    assert_eq!(quiet.delivery, None);
    ingress(offer).unwrap()
}

#[test]
#[ignore = "authenticated Ceres tail origin and actor offer"]
fn carried_protection_blocks_the_repeated_tail_offer() {
    let native = native();
    let seed = origin(&native);
    let original = decode(&seed.wram, Some(ORIGIN)).unwrap();
    let hit = impact(&native);
    let rules = HealthRules::REFERENCE;
    let after_hit = original.play_frame(hit, &rules);
    assert_ne!(after_hit.state.protection, ProtectionFrames::ZERO);
    let quiet = after_hit.state.play_frame(Impact::Absent, &rules);
    assert_eq!(after_hit.state.play_frame(hit, &rules), quiet);
    assert_eq!(quiet.warning_sound, None);
}

struct Gauge {
    owner: ::hud::HudState,
    pictures: ::hud::HudPictures,
    map: ::hud::SamusMap,
    steps: [GaugeStep; 2],
}

fn hud_operands(
    native: &Path,
    window: &Window,
    seed: &oracle_record::FrameRecord,
) -> [::hud::FrameInputs; 2] {
    let input = hud_inputs::load(
        &file(HUD_FILE, HUD_PIN),
        native,
        window,
        &hud_inputs::Origin {
            pin: Sha256::of(&seed.wram).to_string(),
            wram: seed.wram.clone(),
        },
    )
    .unwrap();
    input.try_into().unwrap()
}

fn played_inputs(
    health: player::health::State,
    hit: Impact,
    [hit_operands, quiet_operands]: [::hud::FrameInputs; 2],
) -> [::hud::FrameInputs; 2] {
    let rules = HealthRules::REFERENCE;
    let after_hit = health.play_frame(hit, &rules).state;
    [
        ::hud::FrameInputs {
            energy: after_hit.energy.whole,
            ..hit_operands
        },
        ::hud::FrameInputs {
            energy: after_hit
                .play_frame(Impact::Absent, &rules)
                .state
                .energy
                .whole,
            ..quiet_operands
        },
    ]
}

fn expected_steps(native: &Path, window: &Window) -> [Expected; 2] {
    let expected = super::observations::load(
        &file(
            "ceres-health-tail-v1/expected.toml",
            "2ac1c47aa9f02c1b9ac9a94bc4f93b3935c241e17a0f382536bba503a8be3bf4",
        ),
        native,
        window,
    )
    .unwrap();
    expected.try_into().ok().unwrap()
}

struct GaugeStep {
    input: ::hud::FrameInputs,
    expected: Expected,
}

impl Gauge {
    fn load() -> Self {
        let native = native();
        let seed = origin(&native);
        let rom = PathBuf::from(env::var_os("SM_ROM").unwrap());
        let assets = crate::replay::cartridge::load(&rom).unwrap();
        let map = hud::map(&assets.screens, &seed.wram).unwrap();
        let window = Window {
            row: ROW.to_owned(),
            origin: ORIGIN,
            cuts: 993..=994,
        };
        let operands = hud_operands(&native, &window, &seed);
        let health = decode(&seed.wram, Some(ORIGIN)).unwrap();
        let [hit, quiet] = played_inputs(health, impact(&native), operands);
        let [hit_expected, quiet_expected] = expected_steps(&native, &window);
        Self {
            owner: hud::decode_state(&seed.wram).unwrap(),
            pictures: game::content::hud_pictures(assets.screens.hud),
            map,
            steps: [
                GaugeStep {
                    input: hit,
                    expected: hit_expected,
                },
                GaugeStep {
                    input: quiet,
                    expected: quiet_expected,
                },
            ],
        }
    }

    fn step(&self, owner: &mut ::hud::HudState, input: &::hud::FrameInputs) {
        let output = owner
            .frame_of_play(
                ::hud::HudContent {
                    look: ::hud::HudLook {
                        rules: &::hud::Rules::reference(),
                        pictures: &self.pictures,
                    },
                    map: &self.map,
                },
                input,
            )
            .unwrap();
        assert_eq!(output.events, []);
    }
}

#[test]
#[ignore = "authenticated HUD content and Ceres tail observations"]
fn dormant_off_map_operands_leave_gauge_and_map_unchanged() {
    let gauge = Gauge::load();
    let mut original = gauge.owner.clone();
    let mut perturbed = original.clone();
    assert_eq!(original.mini_map, ::hud::MiniMapPower::Off);
    for step in &gauge.steps {
        let input = step.input;
        let expected = &step.expected;
        gauge.step(&mut original, &input);
        let mini_map = input.mini_map;
        let different = ::hud::FrameInputs {
            mini_map: ::hud::MiniMapInputs {
                position: types::Pair {
                    x: u16::MAX,
                    y: u16::MAX,
                },
                room: ::hud::Room {
                    cell: types::Pair { x: 55, y: 22 },
                    blocks: types::Pair { x: 1, y: 1 },
                },
                map_collected: match mini_map.map_collected {
                    ::hud::AreaMap::Collected => ::hud::AreaMap::Uncollected,
                    ::hud::AreaMap::Uncollected => ::hud::AreaMap::Collected,
                },
                ..mini_map
            },
            ..input
        };
        gauge.step(&mut perturbed, &different);
        assert_eq!(perturbed, original);
        assert_eq!(gauge_words(&original).unwrap(), expected.gauge_words());
    }
}

#[test]
#[ignore = "authenticated HUD content and a constructed stale gauge"]
fn equal_energy_does_not_refresh_stale_gauge_words() {
    let gauge = Gauge::load();
    let mut current = gauge.owner.clone();
    let stale = current.clone();
    let [GaugeStep { input: hit, .. }, GaugeStep { input: quiet, .. }] = &gauge.steps;
    let stale_words = gauge_words(&stale).unwrap();
    gauge.step(&mut current, hit);
    assert_ne!(gauge_words(&current).unwrap(), stale_words);
    let stale_shown = stale.shown;
    let mut caught_up = ::hud::HudState {
        shown: ::hud::Shown {
            energy: current.shown.energy,
            ..stale_shown
        },
        ..stale
    };
    gauge.step(&mut caught_up, quiet);
    assert_eq!(gauge_words(&caught_up).unwrap(), stale_words);
}
