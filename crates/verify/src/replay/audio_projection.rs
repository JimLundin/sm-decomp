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
        if self.field.starts_with("effect.") && self.field.ends_with(RELEASE_ACTIVE) {
            matches!(self.value, SemanticValue::ReleasePhase(_))
        } else if self.field.starts_with(ECHO_VOICE) {
            matches!(self.value, SemanticValue::EchoInput(_))
        } else if self.field == ECHO_ENABLED {
            matches!(self.value, SemanticValue::EchoWrites(_))
        } else {
            matches!(self.value, SemanticValue::Quantity(_))
        }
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

fn quantity(out: &mut Vec<SemanticObservation>, field: String, value: i64) {
    out.push(SemanticObservation {
        field,
        value: SemanticValue::Quantity(value),
    });
}

#[must_use]
pub(super) fn project(state: &State) -> Vec<SemanticObservation> {
    let mut out = Vec::new();
    for (group, saved) in &state.groups {
        let name = match group {
            SoundGroup::Action => "Action",
            SoundGroup::Ambient => "Ambient",
            SoundGroup::Contact => "Contact",
        };
        for (part, release) in saved.history.iter().enumerate() {
            let phase = match release {
                ReleaseMemory::Inactive => ReleasePhase::Inactive,
                ReleaseMemory::Active(_) => ReleasePhase::Active,
            };
            out.push(SemanticObservation {
                field: format!("effect.{name}.part{part}{RELEASE_ACTIVE}"),
                value: SemanticValue::ReleasePhase(phase),
            });
            quantity(
                &mut out,
                format!("effect.{name}.part{part}.release_remaining"),
                i64::from(release.remaining()),
            );
        }
    }
    for (index, track) in state.song.tracks.iter().enumerate() {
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
        for QuantityRow { name, value } in [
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
        ] {
            quantity(&mut out, format!("track{index}.{name}"), value);
        }
        if let Some(ramp) = &track.ramp {
            quantity(
                &mut out,
                format!("track{index}.ramp_target"),
                i64::from(ramp.target),
            );
            quantity(
                &mut out,
                format!("track{index}.ramp_increment"),
                i64::from(ramp.increment),
            );
        }
    }
    mix_fields(&state.song.mix, &mut out);
    out
}

fn mix_fields(mix: &sound::SongMix, out: &mut Vec<SemanticObservation>) {
    for (index, voice) in [
        sound::VoiceId::FirstMusic,
        sound::VoiceId::SecondMusic,
        sound::VoiceId::Effect(sound::EffectVoiceId::V2),
        sound::VoiceId::Effect(sound::EffectVoiceId::V3),
        sound::VoiceId::Effect(sound::EffectVoiceId::V4),
        sound::VoiceId::Effect(sound::EffectVoiceId::V5),
        sound::VoiceId::Effect(sound::EffectVoiceId::V6),
        sound::VoiceId::Effect(sound::EffectVoiceId::V7),
    ]
    .iter()
    .enumerate()
    {
        let input = if mix.echo_voices.contains(voice) {
            EchoInput::Included
        } else {
            EchoInput::Excluded
        };
        out.push(SemanticObservation {
            field: format!("{ECHO_VOICE}{index}"),
            value: SemanticValue::EchoInput(input),
        });
    }
    out.push(SemanticObservation {
        field: String::from(ECHO_ENABLED),
        value: SemanticValue::EchoWrites(mix.echo_enabled),
    });
    mix_quantities(mix, out);
}

fn mix_quantities(mix: &sound::SongMix, out: &mut Vec<SemanticObservation>) {
    let Loudness(master) = mix.master;
    for QuantityRow { name, value } in [
        QuantityRow::new("percussion", mix.percussion),
        QuantityRow::new("master", master),
        QuantityRow::new("echo_left", mix.echo_left),
        QuantityRow::new("echo_right", mix.echo_right),
        QuantityRow::new("echo_delay", u16::from(mix.echo_delay)),
        QuantityRow::new("feedback", u16::from(mix.feedback)),
        QuantityRow::new("filter", mix.filter),
    ] {
        quantity(out, format!("mix.{name}"), i64::from(value));
    }
}

#[cfg(test)]
mod tests;
