use std::env;
use std::path::{Path, PathBuf};

use player::health::{HealthRules, Impact, ProtectionFrames, WarningSound};

use super::{Expected, decode, hud_inputs, observations::gauge_words};
use crate::lock::Sha256;
use crate::replay::{data_failure, hud, index::FixtureFile, index::Window, result::Outcome};
use serde::Deserialize;
use types::WholeEnergy;

#[derive(Deserialize)]
struct Tape<T> {
    row: String,
    opportunity: Vec<T>,
}

impl<T> Tape<T> {
    pub(super) fn frames(
        self,
        window: &Window<'_>,
        at: impl Fn(&T) -> u64,
    ) -> Result<Vec<T>, Outcome> {
        if self.row != window.row || self.opportunity.iter().map(at).ne(window.cuts.clone()) {
            return Err(data_failure(None, "Health tail row and schedule"));
        }
        Ok(self.opportunity)
    }
}

#[derive(Deserialize)]
pub(super) struct WramTape<T> {
    initial_cut: u64,
    initial_wram_sha256: String,
    #[serde(flatten)]
    tape: Tape<T>,
}

impl<T> WramTape<T> {
    pub(super) fn frames(
        self,
        window: &Window<'_>,
        wram_pin: &str,
        at: impl Fn(&T) -> u64,
    ) -> Result<Vec<T>, Outcome> {
        if self.initial_cut != window.origin || self.initial_wram_sha256 != wram_pin {
            return Err(data_failure(
                Some(window.origin),
                "Health tail origin WRAM and cut",
            ));
        }
        self.tape.frames(window, at)
    }
}

#[derive(Deserialize)]
struct OfferSource {
    initial_cut: u64,
    #[serde(flatten)]
    tape: Tape<OfferAtCut>,
}

#[derive(Deserialize)]
struct OfferAtCut {
    end_cut: u64,
    actor_protection_access: ProtectionAccess,
    delivery: Option<Delivery>,
}

#[derive(Deserialize)]
enum ProtectionAccess {
    ReadCurrent,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    damage_whole: u16,
}

fn ingress(offer: &OfferAtCut) -> Result<Impact, Outcome> {
    let ProtectionAccess::ReadCurrent = offer.actor_protection_access;
    let Some(Delivery { damage_whole }) = &offer.delivery else {
        return Ok(Impact::Absent);
    };
    let worth = WholeEnergy::new(*damage_whole)
        .ok_or_else(|| data_failure(Some(offer.end_cut), "Health tail delivery"))?;
    Ok(Impact::EligibleHit { worth })
}

const ROW: &str = "chain-any-0006-E0B5";
const ORIGIN: u64 = 992;
const ORIGIN_RECORD: &str = "ceres-tail-origin-v1/cut-992.record";
const ORIGIN_PIN: &str = "cf504051ba137e996f1f9f52f5eb97357d302aae987a2163b00d7af7c6337d7b";
const OFFER_FILE: &str = "ceres-tail-offer-v1/actor-offer.toml";
const OFFER_PIN: &str = "23b8deabfaa84f7129bf4f46b36f1027c53a3e067b9d2115a12b8e476b7e568c";
const HUD_FILE: &str = "ceres-health-hud-operands-v1/hud-operands.toml";
const HUD_PIN: &str = "a081de5b1d80cf60a7f0a1a475dbcf54efb2d8372fc15ae3ee6db0dfc51f2fec";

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
    assert_eq!(source.tape.row, ROW);
    let [offer, quiet] = source.tape.opportunity.as_slice() else {
        panic!("two actor opportunities");
    };
    assert!(matches!(offer.delivery, Some(Delivery { .. })));
    assert!(quiet.delivery.is_none());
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
    assert_eq!(quiet.warning_sound, WarningSound::None);
}

struct Gauge {
    owner: ::hud::HudState,
    pictures: ::hud::HudPictures,
    map: ::hud::HerMap,
    inputs: [::hud::FrameInputs; 2],
    expected: Vec<Expected>,
}

impl Gauge {
    fn load() -> Self {
        let native = native();
        let seed = origin(&native);
        let rom = PathBuf::from(env::var_os("SM_ROM").unwrap());
        let hud = hud::Content::load(&rom).unwrap();
        let map = hud.map(&seed.wram).unwrap().clone();
        let window = Window {
            row: ROW,
            origin: ORIGIN,
            cuts: 993..=994,
        };
        let input = hud_inputs::load(
            &file(HUD_FILE, HUD_PIN),
            &native,
            &window,
            hud_inputs::Origin {
                pin: &Sha256::of(&seed.wram).to_string(),
                wram: &seed.wram,
            },
        )
        .unwrap();
        let [mut hit, mut quiet] = input.try_into().unwrap();
        let health = decode(&seed.wram, Some(ORIGIN)).unwrap();
        let rules = HealthRules::REFERENCE;
        let after_hit = health.play_frame(impact(&native), &rules).state;
        hit.energy = after_hit.energy.whole;
        quiet.energy = after_hit
            .play_frame(Impact::Absent, &rules)
            .state
            .energy
            .whole;
        let expected = super::observations::load(
            &file(
                "ceres-health-tail-v1/expected.toml",
                "813b6b8d06f6826b78925ae426278f288d7329f9167c8492d018667ebb9b6884",
            ),
            &native,
            &window,
        )
        .unwrap();
        Self {
            owner: hud::decode_state(&seed.wram).unwrap(),
            pictures: hud.pictures,
            map,
            inputs: [hit, quiet],
            expected,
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
        assert!(output.events.is_empty());
    }
}

#[test]
#[ignore = "authenticated HUD content and Ceres tail observations"]
fn dormant_off_map_operands_leave_gauge_and_map_unchanged() {
    let gauge = Gauge::load();
    let mut original = gauge.owner.clone();
    let mut perturbed = original.clone();
    assert_eq!(original.mini_map, ::hud::MiniMapPower::Off);
    for (input, expected) in gauge.inputs.iter().zip(&gauge.expected) {
        gauge.step(&mut original, input);
        let mut different = *input;
        different.mini_map.position = types::Pair {
            x: u16::MAX,
            y: u16::MAX,
        };
        different.mini_map.room.cell = types::Pair { x: 55, y: 22 };
        different.mini_map.room.blocks = types::Pair { x: 1, y: 1 };
        different.mini_map.map_collected = match different.mini_map.map_collected {
            ::hud::AreaMap::Collected => ::hud::AreaMap::Uncollected,
            ::hud::AreaMap::Uncollected => ::hud::AreaMap::Collected,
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
    let mut stale = current.clone();
    let [hit, quiet] = gauge.inputs;
    let stale_words = gauge_words(&stale).unwrap();
    gauge.step(&mut current, &hit);
    assert_ne!(gauge_words(&current).unwrap(), stale_words);
    stale.shown.energy = current.shown.energy;
    gauge.step(&mut stale, &quiet);
    assert_eq!(gauge_words(&stale).unwrap(), stale_words);
}
