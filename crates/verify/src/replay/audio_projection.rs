use super::{Outcome, compare::Observation};
use serde::{Deserialize, Serialize};
use sound::{
    EchoWrites, Loudness, MusicTurns, PitchOffset, ReleaseMemory, SoundGroup, State, TimbreId,
    TrackPosition,
};

const RELEASE_ACTIVE: &str = ".release_active";
const ECHO_VOICE: &str = "mix.echo_voice";
const ECHO_ENABLED: &str = "mix.echo_enabled";

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SemanticValue {
    Quantity(i64),
    ReleasePhase(ReleasePhase),
    EchoInput(EchoInput),
    EchoWrites(EchoWrites),
}

#[derive(Debug, PartialEq, Eq)]
enum ValueKind {
    Quantity,
    ReleasePhase,
    EchoInput,
    EchoWrites,
}

impl SemanticValue {
    const fn kind(self) -> ValueKind {
        match self {
            Self::Quantity(_) => ValueKind::Quantity,
            Self::ReleasePhase(_) => ValueKind::ReleasePhase,
            Self::EchoInput(_) => ValueKind::EchoInput,
            Self::EchoWrites(_) => ValueKind::EchoWrites,
        }
    }
}

fn declared_kind(field: &str) -> ValueKind {
    if field.starts_with("effect.") && field.ends_with(RELEASE_ACTIVE) {
        ValueKind::ReleasePhase
    } else {
        match (field.strip_prefix(ECHO_VOICE), field) {
            (Some(_), _) => ValueKind::EchoInput,
            (None, ECHO_ENABLED) => ValueKind::EchoWrites,
            (None, _) => ValueKind::Quantity,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
enum ReleasePhase {
    Inactive,
    Active,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
enum EchoInput {
    Included,
    Excluded,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SemanticObservation {
    field: String,
    value: SemanticValue,
}

impl SemanticObservation {
    pub(super) fn has_declared_value(&self) -> bool {
        self.value.kind() == declared_kind(&self.field)
    }

    pub(super) fn observe(&self) -> Result<Observation, Outcome> {
        let field = self.field.as_str();
        match self.value {
            SemanticValue::Quantity(value) => Ok(Observation::quantity(field, value)),
            SemanticValue::ReleasePhase(phase) => Observation::encoded(field, &phase),
            SemanticValue::EchoInput(input) => Observation::encoded(field, &input),
            SemanticValue::EchoWrites(writes) => Observation::encoded(field, &writes),
        }
    }
}

struct QuantityRow<T> {
    name: &'static str,
    value: T,
}

impl<T> QuantityRow<T> {
    const fn new(name: &'static str, value: T) -> Self {
        Self { name, value }
    }
}

const fn quantity(field: String, value: i64) -> SemanticObservation {
    SemanticObservation {
        field,
        value: SemanticValue::Quantity(value),
    }
}

#[must_use]
pub(super) fn project(state: &State) -> Vec<SemanticObservation> {
    state
        .groups
        .iter()
        .flat_map(|(group, saved)| group_fields(group, saved))
        .chain(
            state
                .song
                .tracks
                .iter()
                .enumerate()
                .flat_map(|(index, track)| track_fields(index, track)),
        )
        .chain(mix_fields(&state.song.mix))
        .collect()
}

fn group_fields(group: SoundGroup, saved: &sound::GroupState) -> Vec<SemanticObservation> {
    let name = match group {
        SoundGroup::Action => "Action",
        SoundGroup::Ambient => "Ambient",
        SoundGroup::Contact => "Contact",
    };
    saved
        .history
        .iter()
        .copied()
        .enumerate()
        .flat_map(|(part, release)| part_fields(name, part, release))
        .collect()
}

fn part_fields(name: &str, part: usize, release: ReleaseMemory) -> [SemanticObservation; 2] {
    let phase = match release {
        ReleaseMemory::Inactive => ReleasePhase::Inactive,
        ReleaseMemory::Active(_) => ReleasePhase::Active,
    };
    [
        SemanticObservation {
            field: format!("effect.{name}.part{part}{RELEASE_ACTIVE}"),
            value: SemanticValue::ReleasePhase(phase),
        },
        quantity(
            format!("effect.{name}.part{part}.release_remaining"),
            i64::from(release.remaining()),
        ),
    ]
}

fn ramp_fields(index: usize, ramp: &sound::LoudnessRamp) -> [SemanticObservation; 2] {
    [
        quantity(format!("track{index}.ramp_target"), i64::from(ramp.target)),
        quantity(
            format!("track{index}.ramp_increment"),
            i64::from(ramp.increment),
        ),
    ]
}

fn track_fields(index: usize, track: &sound::TrackState) -> Vec<SemanticObservation> {
    let repeats = match track.position {
        TrackPosition::Root { .. } => 0,
        TrackPosition::Repeated { remaining, .. } => remaining.get(),
    };
    let offset = match track.offset {
        PitchOffset::Zero => 0_u8,
    };
    let MusicTurns(note) = track.note;
    let MusicTurns(duration) = track.duration;
    let Loudness(loudness) = track.loudness;
    let TimbreId(timbre) = track.timbre;
    [
        QuantityRow::new("note", i64::from(note.get())),
        QuantityRow::new("release", i64::from(track.release)),
        QuantityRow::new("duration", i64::from(duration.get())),
        QuantityRow::new("articulation", i64::from(track.articulation)),
        QuantityRow::new("repeats", i64::from(repeats)),
        QuantityRow::new("pitch", i64::from(track.pitch.get())),
        QuantityRow::new("loudness", i64::from(loudness)),
        QuantityRow::new(
            "ramp_remaining",
            i64::from(
                track
                    .ramp
                    .as_ref()
                    .map(|ramp| ramp.remaining.get())
                    .unwrap_or_default(),
            ),
        ),
        QuantityRow::new("timbre", i64::from(timbre)),
        QuantityRow::new("offset", i64::from(offset)),
        QuantityRow::new("strength", i64::from(track.strength)),
    ]
    .into_iter()
    .map(|QuantityRow { name, value }| quantity(format!("track{index}.{name}"), value))
    .chain(track.ramp.iter().flat_map(|ramp| ramp_fields(index, ramp)))
    .collect()
}

fn mix_fields(mix: &sound::SongMix) -> impl Iterator<Item = SemanticObservation> {
    let Loudness(master) = mix.master;
    [
        sound::VoiceId::FirstMusic,
        sound::VoiceId::SecondMusic,
        sound::VoiceId::Effect(sound::EffectVoiceId::V2),
        sound::VoiceId::Effect(sound::EffectVoiceId::V3),
        sound::VoiceId::Effect(sound::EffectVoiceId::V4),
        sound::VoiceId::Effect(sound::EffectVoiceId::V5),
        sound::VoiceId::Effect(sound::EffectVoiceId::V6),
        sound::VoiceId::Effect(sound::EffectVoiceId::V7),
    ]
    .into_iter()
    .enumerate()
    .map(move |(index, voice)| SemanticObservation {
        field: format!("{ECHO_VOICE}{index}"),
        value: SemanticValue::EchoInput(echo_input(mix, voice)),
    })
    .chain([SemanticObservation {
        field: String::from(ECHO_ENABLED),
        value: SemanticValue::EchoWrites(mix.echo_enabled),
    }])
    .chain(
        [
            QuantityRow::new("percussion", mix.percussion),
            QuantityRow::new("master", master),
            QuantityRow::new("echo_left", mix.echo_left),
            QuantityRow::new("echo_right", mix.echo_right),
            QuantityRow::new("echo_delay", u16::from(mix.echo_delay)),
            QuantityRow::new("feedback", u16::from(mix.feedback)),
            QuantityRow::new("filter", mix.filter),
        ]
        .into_iter()
        .map(|QuantityRow { name, value }| quantity(format!("mix.{name}"), i64::from(value))),
    )
}

fn echo_input(mix: &sound::SongMix, voice: sound::VoiceId) -> EchoInput {
    if mix.echo_voices.contains(&voice) {
        EchoInput::Included
    } else {
        EchoInput::Excluded
    }
}

#[cfg(test)]
mod tests;
