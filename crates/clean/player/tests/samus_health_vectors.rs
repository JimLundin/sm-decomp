use player::health::{
    EnergyAmount, HealthRules, Impact, PlayedFrame, ProtectionFrames, State, Warning,
};
use serde::Deserialize;
use sound::{CueId, EffectOffer};
use types::WholeEnergy;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum WarningSound {
    None,
    Start,
    Stop,
}

impl WarningSound {
    const fn offer(self) -> Option<EffectOffer> {
        match self {
            Self::None => None,
            Self::Start => Some(EffectOffer::usual(CueId::LowEnergyWarning)),
            Self::Stop => Some(EffectOffer::usual(CueId::ContactSilence)),
        }
    }
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Admission {
    Supported,
    Unsupported,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<String>,
    before: Snapshot,
    after: Option<Snapshot>,
    sound: Option<WarningSound>,
    inputs: Option<Context>,
    refill: Option<Refill>,
    start: Option<PlayStart>,
    ring_protection: Option<RingProtection>,
    protection_drawn: Option<ProtectionFrames>,
    rules: Option<RuleOverrides>,
    continues: Option<String>,
    evidence_kind: Option<EvidenceKind>,
    unsupported: Option<Admission>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleOverrides {
    warning_threshold: WholeEnergy,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Refill {
    capacity: WholeEnergy,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayStart {
    energy: WholeEnergy,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct RingProtection {
    frames: Option<ProtectionFrames>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum Source {
    #[serde(rename = "recorded")]
    Recorded,
    #[serde(rename = "constructed")]
    Constructed,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum EvidenceKind {
    IntegrationAdmission,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    energy_whole: WholeEnergy,
    energy_fraction: u16,
    pending_whole: WholeEnergy,
    pending_fraction: u16,
    warning: Warning,
    protection: ProtectionFrames,
}

impl From<Snapshot> for State {
    fn from(value: Snapshot) -> Self {
        Self {
            energy: EnergyAmount {
                whole: value.energy_whole,
                fraction: value.energy_fraction,
            },
            pending_loss: EnergyAmount {
                whole: value.pending_whole,
                fraction: value.pending_fraction,
            },
            warning: value.warning,
            protection: value.protection,
        }
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Context {
    time: Time,
    suit: Suit,
    impact_worth: Option<WholeEnergy>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum Time {
    Running,
    Stopped,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum Suit {
    #[serde(rename = "NeitherSuit")]
    Neither,
    #[serde(rename = "VariaSuit")]
    Varia,
    #[serde(rename = "GravitySuit")]
    Gravity,
}

fn vectors() -> Result<Vec<Vector>, Box<dyn std::error::Error>> {
    Ok(toml::from_str::<Vectors>(&vector_file::read("samus-health")?)?.vector)
}

fn restored(state: State) -> Result<State, Box<dyn std::error::Error>> {
    let serialized = toml::to_string(&state)?;
    Ok(toml::from_str(&serialized)?)
}

impl Vector {
    const fn rules(&self) -> HealthRules {
        let Some(rules) = &self.rules else {
            return HealthRules::REFERENCE;
        };
        HealthRules {
            warning_threshold: rules.warning_threshold,
        }
    }
}

impl Vector {
    fn impact(&self) -> Impact {
        let Some(worth) = self.inputs.as_ref().and_then(|inputs| inputs.impact_worth) else {
            return Impact::Absent;
        };
        Impact::EligibleHit { worth }
    }

    fn play(&self, start: State) -> PlayedFrame {
        start.play_frame(self.impact(), &self.rules())
    }
}

fn verify_frame(vector: &Vector, start: State) -> Result<State, Box<dyn std::error::Error>> {
    let id = &vector.id;
    assert_eq!(start, State::from(vector.before), "{id} before");
    let restored_start = restored(start)?;
    assert_eq!(restored_start, start, "{id} restored before");

    let played = vector.play(start);
    assert_eq!(vector.play(restored_start), played, "{id} restored frame");
    let expected = State::from(vector.after.ok_or("admitted vector lacks after")?);
    assert_eq!(played.state, expected, "{id} after");
    assert_eq!(
        Some(played.warning_sound),
        vector.sound.map(WarningSound::offer),
        "{id} sound"
    );
    if let Some(drawn) = vector.protection_drawn {
        assert_eq!(played.protection_drawn, drawn, "{id} protection drawn");
    }
    assert_eq!(restored(played.state)?, played.state, "{id} restored after");

    let next = played.state.play_frame(Impact::Absent, &vector.rules());
    assert_eq!(
        (
            next.state.energy,
            next.state.pending_loss,
            next.warning_sound
        ),
        (played.state.energy, EnergyAmount::ZERO, None),
        "{id} following frame"
    );
    Ok(played.state)
}

enum OwnerUpdate {
    Refill(Refill),
    Start(PlayStart),
    Ring(RingProtection),
}

impl OwnerUpdate {
    const fn apply(&self, state: State) -> State {
        match self {
            Self::Refill(refill) => state.refilled(refill.capacity),
            Self::Start(start) => State::start_of_play(start.energy),
            Self::Ring(ring) => match ring.frames {
                Some(frames) => state.apply_ring_protection(frames),
                None => state,
            },
        }
    }
}

fn verify_owner_update(
    vector: &Vector,
    start: State,
    operation: &OwnerUpdate,
) -> Result<State, Box<dyn std::error::Error>> {
    let id = &vector.id;
    assert_eq!(start, State::from(vector.before), "{id} before");
    assert_eq!(vector.inputs, None, "{id} inputs");
    assert_eq!(vector.sound, None, "{id} sound");
    assert_eq!(vector.protection_drawn, None, "{id} protection drawn");
    assert_eq!(
        vector.rules.as_ref().map(|rules| rules.warning_threshold),
        None,
        "{id} rules"
    );
    let update = |state| operation.apply(state);
    let updated = update(start);
    assert_eq!(update(restored(start)?), updated, "{id} restored update");
    let expected = State::from(vector.after.ok_or("owner update lacks after")?);
    assert_eq!(updated, expected, "{id} after");
    assert_eq!(restored(updated)?, updated, "{id} restored after");
    Ok(updated)
}

fn verify(vector: &Vector, start: State) -> Result<State, Box<dyn std::error::Error>> {
    match (vector.refill, vector.start, vector.ring_protection) {
        (None, None, None) => verify_frame(vector, start),
        (Some(refill), None, None) => {
            verify_owner_update(vector, start, &OwnerUpdate::Refill(refill))
        }
        (None, Some(play_start), None) => {
            verify_owner_update(vector, start, &OwnerUpdate::Start(play_start))
        }
        (None, None, Some(ring)) => verify_owner_update(vector, start, &OwnerUpdate::Ring(ring)),
        _ => Err(format!("{} has multiple owner updates", vector.id).into()),
    }
}

#[test]
fn samus_health_vectors() -> TestResult {
    let data = vectors()?;
    let modelled: Vec<&Vector> = data.iter().filter(|v| v.evidence_kind.is_none()).collect();
    assert_eq!(modelled.len() + 3, data.len());
    assert_eq!(modelled.len(), 46);
    assert_eq!(
        modelled
            .iter()
            .filter(|v| v.ring_protection.is_some())
            .count(),
        3
    );
    assert_eq!(modelled.iter().filter(|v| v.refill.is_some()).count(), 4);
    assert_eq!(modelled.iter().filter(|v| v.start.is_some()).count(), 6);
    let recorded: Vec<&str> = modelled
        .iter()
        .filter(|v| v.source == Source::Recorded)
        .map(|v| v.id.as_str())
        .collect();
    assert_eq!(
        recorded,
        [
            "R-maintenance-current",
            "R-tail-hit",
            "R-tail-protected",
            "R-steam-hit",
            "R-flight-refills",
            "R-landing-site-start",
            "R-intro-creation",
            "R-ceres-new-game",
            "R-ring-protection-contact",
            "R-ring-protection-next"
        ]
    );
    assert_eq!(
        modelled
            .iter()
            .filter(|v| v.source == Source::Constructed)
            .count(),
        36
    );
    for vector in &modelled {
        if let Some(inputs) = &vector.inputs {
            assert_eq!(inputs.time, Time::Running);
            assert_eq!(inputs.suit, Suit::Neither);
        }
        assert_eq!(vector.unsupported, None);
        let _ = verify(vector, State::from(vector.before))?;
        if let Some(previous_id) = &vector.continues {
            let previous = modelled
                .iter()
                .find(|v| &v.id == previous_id)
                .ok_or("unknown continuation")?;
            let carried = verify(previous, State::from(previous.before))?;
            let fresh = restored(carried)?;
            assert_eq!(fresh, carried);
            assert_eq!(verify(vector, carried)?, verify(vector, fresh)?);
        }
    }
    let witness = modelled
        .iter()
        .find(|v| v.source == Source::Recorded)
        .ok_or("missing witness")?;
    assert_eq!(witness.id, "R-maintenance-current");
    assert_eq!(
        State::from(witness.before),
        State::from(witness.after.ok_or("missing witness after")?)
    );
    Ok(())
}

#[test]
fn integration_admission_metadata_is_not_model_coverage() -> TestResult {
    let data = vectors()?;
    let neighbors: Vec<&Vector> = data.iter().filter(|v| v.evidence_kind.is_some()).collect();
    assert_eq!(neighbors.len(), 3);
    for vector in neighbors {
        assert_eq!(
            vector.evidence_kind,
            Some(EvidenceKind::IntegrationAdmission)
        );
        assert_eq!(vector.unsupported, Some(Admission::Unsupported));
        assert_eq!(vector.entries, Vec::<String>::new());
        assert_eq!(vector.after, None);
        assert_eq!(vector.sound, None);
        assert_eq!(
            vector.rules.as_ref().map(|rules| rules.warning_threshold),
            None
        );
        assert_eq!(vector.continues, None);
        assert_eq!(vector.refill.map(|refill| refill.capacity), None);
        assert_eq!(vector.start.map(|start| start.energy), None);
        assert_eq!(vector.ring_protection.map(|ring| ring.frames), None);
        let inputs = vector
            .inputs
            .as_ref()
            .ok_or("admission evidence lacks inputs")?;
        assert_eq!(inputs.impact_worth, None);
        assert_eq!(vector.protection_drawn, None);
        assert_eq!(vector.source, Source::Constructed);
    }
    Ok(())
}

fn independent_state(whole: u16, fraction: u16, warning: Warning) -> Result<State, &'static str> {
    Ok(State {
        energy: EnergyAmount {
            whole: WholeEnergy::new(whole).ok_or("independent energy is out of range")?,
            fraction,
        },
        pending_loss: EnergyAmount::ZERO,
        warning,
        protection: ProtectionFrames::ZERO,
    })
}

fn check_independent_loss(initial: State, pending: u16, fraction: u16) -> TestResult {
    let energy = initial.energy;
    let warning = initial.warning;
    let state = State {
        pending_loss: EnergyAmount {
            whole: WholeEnergy::new(pending).ok_or("pending loss is out of range")?,
            fraction,
        },
        ..initial
    };
    assert_eq!(state.energy, energy);
    assert_eq!(state.warning, warning);
    {
        let fresh = restored(state)?;
        assert_eq!(fresh, state);
    }
    for threshold in [0, 30, 32767] {
        let rules = HealthRules {
            warning_threshold: WholeEnergy::new(threshold)
                .ok_or("warning threshold is out of range")?,
        };
        let fresh = restored(state)?;
        let played = state.play_frame(Impact::Absent, &rules);
        assert_eq!(fresh.play_frame(Impact::Absent, &rules), played);
        assert_eq!(played.state.pending_loss, EnergyAmount::ZERO);
        assert_eq!(restored(played.state)?, played.state);
    }
    Ok(())
}

struct EnergyParts {
    whole: u16,
    fraction: u16,
}

fn check_losses(state: State) -> TestResult {
    for EnergyParts { whole, fraction } in [
        EnergyParts {
            whole: 0,
            fraction: 0,
        },
        EnergyParts {
            whole: 0,
            fraction: 65535,
        },
        EnergyParts {
            whole: 1,
            fraction: 1,
        },
        EnergyParts {
            whole: 32767,
            fraction: 65535,
        },
    ] {
        check_independent_loss(state, whole, fraction)?;
    }
    Ok(())
}

#[test]
fn independent_quantities_and_fresh_complete_restoration() -> TestResult {
    let amounts = [0, 1, 31, 32767]
        .into_iter()
        .flat_map(|whole| [0, 1, 65535].map(|fraction| EnergyParts { whole, fraction }));
    for EnergyParts { whole, fraction } in amounts {
        for warning in [Warning::Off, Warning::On] {
            let state = independent_state(whole, fraction, warning)?;
            check_losses(state)?;
        }
    }
    Ok(())
}

#[test]
fn excess_fractional_loss_clears_nonzero_starting_fraction() -> TestResult {
    let state = State {
        energy: EnergyAmount {
            whole: WholeEnergy::ZERO,
            fraction: 1,
        },
        pending_loss: EnergyAmount {
            whole: WholeEnergy::ZERO,
            fraction: 2,
        },
        warning: Warning::Off,
        protection: ProtectionFrames::HIT_GRANT,
    };

    let played = state.play_frame(Impact::Absent, &HealthRules::REFERENCE);
    assert_eq!(
        played.state,
        State {
            energy: EnergyAmount {
                whole: WholeEnergy::ZERO,
                fraction: 0,
            },
            pending_loss: EnergyAmount {
                whole: WholeEnergy::ZERO,
                fraction: 0,
            },
            warning: Warning::On,
            protection: ProtectionFrames::new(95).ok_or("95 frames is in range")?,
        }
    );
    assert_eq!(played.warning_sound, WarningSound::Start.offer());
    assert_eq!(played.protection_drawn, ProtectionFrames::HIT_GRANT);
    Ok(())
}

#[test]
fn checked_ranges() -> TestResult {
    assert_eq!(HealthRules::REFERENCE.warning_threshold.get(), 30);
    assert_eq!(WholeEnergy::MAX.get(), 32767);
    assert_eq!(WholeEnergy::new(32768), None);
    assert_eq!(
        toml::from_str::<HealthRules>("warning_threshold = 32768")
            .ok()
            .map(|decoded| decoded.warning_threshold),
        None
    );
    assert_eq!(
        toml::from_str::<HealthRules>("warning_threshold = -1")
            .ok()
            .map(|decoded| decoded.warning_threshold),
        None
    );
    let state = independent_state(32767, 65535, Warning::On)?;
    let text = toml::to_string(&state)?;
    assert_eq!(
        toml::from_str::<State>(&text.replace("32767", "32768"))
            .ok()
            .map(|decoded| decoded.energy.whole),
        None
    );
    assert_eq!(
        ProtectionFrames::new(96).map(ProtectionFrames::get),
        Some(96)
    );
    assert_eq!(ProtectionFrames::new(97), None);
    assert_eq!(
        toml::from_str::<State>(&text.replace("protection = 0", "protection = 97"))
            .ok()
            .map(|decoded| decoded.protection),
        None
    );
    assert_eq!(
        toml::from_str::<State>(&text.replace("protection = 0", "protection = -1"))
            .ok()
            .map(|decoded| decoded.protection),
        None
    );
    assert_eq!(
        toml::from_str::<State>(&text.replace("protection = 0", ""))
            .ok()
            .map(|decoded| decoded.protection),
        None
    );
    let at_grant = toml::from_str::<State>(&text.replace("protection = 0", "protection = 96"))?;
    assert_eq!(at_grant.protection, ProtectionFrames::HIT_GRANT);
    assert_eq!(
        toml::from_str::<State>(&text.replace("protection = 0", "protection = 256"))
            .ok()
            .map(|decoded| decoded.protection),
        None
    );
    assert_eq!(ProtectionFrames::ZERO.get(), 0);
    assert_eq!(ProtectionFrames::HIT_GRANT.get(), 96);
    Ok(())
}

#[test]
fn a_frame_spent_without_protection_leaves_none() -> TestResult {
    let state = independent_state(99, 0, Warning::Off)?;
    let played = state.play_frame(Impact::Absent, &HealthRules::REFERENCE);
    assert_eq!(played.protection_drawn, ProtectionFrames::ZERO);
    assert_eq!(played.state.protection, ProtectionFrames::ZERO);
    Ok(())
}
