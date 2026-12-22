use serde::Deserializer;
use serde::de::{Error as _, MapAccess, Visitor};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub use sound::audio::{
    Articulation, Content, CueAllowance, CueId, EffectClip, EffectPartContent, EffectPitch,
    EffectSpan, EffectTurns, EffectVoiceId, MusicEvent, MusicTurns, MusicalPitch, PitchMotion,
    PitchOffset, ResidentMusicReply, SoundGroup, TimbreId, TrackContent, VoiceId,
};
pub use sound::{EffectBank, EffectBankRow, EffectOccasion, EffectOffer};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ResidentAudio {
    pub content: Content,
    pub music_reply: ResidentMusicReply,
    pub echo_delay: u8,
    pub instruments: Vec<Instrument>,
    pub samples: Vec<SampleSource>,
    #[serde(deserialize_with = "read_aliases")]
    pub aliases: CueAliases,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    Resources,
    CueAliases,
}

const RESIDENT_CUES: usize = 8;
const MOST_ECHO_DELAY: u8 = 15;
const SAMPLE_BLOCK: u32 = 16;

impl ResidentAudio {
    pub fn fits(&self) -> Result<(), Unfit> {
        if self.echo_delay > MOST_ECHO_DELAY
            || self.content.tracks.len() != 2
            || self.content.effects.len() != RESIDENT_CUES
            || self.aliases.len() != RESIDENT_CUES
            || self.instruments.is_empty()
            || self
                .instruments
                .iter()
                .any(|instrument| self.samples.get(usize::from(instrument.sample.0)).is_none())
            || self.samples.iter().any(unfit_sample)
        {
            return Err(Unfit::Resources);
        }
        check_aliases(&self.content, &self.aliases)
    }
}

fn check_aliases(content: &Content, aliases: &CueAliases) -> Result<(), Unfit> {
    let mut ports = BTreeSet::new();
    for &cue in content.effects.keys() {
        let alias = aliases.get(cue_name(cue)).ok_or(Unfit::CueAliases)?;
        if alias.byte == 0
            || content.effect_bank.queue(cue) != Ok(alias.group)
            || !ports.insert((alias.group, alias.byte))
        {
            return Err(Unfit::CueAliases);
        }
    }
    Ok(())
}

const fn unfit_sample(sample: &SampleSource) -> bool {
    sample.frames == 0
        || !sample.frames.is_multiple_of(SAMPLE_BLOCK)
        || matches!(
            sample.loop_from,
            Some(start) if start >= sample.frames || !start.is_multiple_of(SAMPLE_BLOCK)
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Instrument {
    pub sample: SampleId,
    pub envelope: Envelope,
    pub pitch_scale: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SampleId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Envelope {
    pub attack_decay: u8,
    pub sustain: u8,
    pub gain: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SampleSource {
    pub frames: u32,
    pub loop_from: Option<u32>,
    pub source_sha256: [u8; 32],
}

pub type CueAliases = BTreeMap<String, CueAlias>;

fn add_alias<'de, A: MapAccess<'de>>(
    aliases: &mut CueAliases,
    name: String,
    map: &mut A,
) -> Result<(), A::Error> {
    let Entry::Vacant(slot) = aliases.entry(name) else {
        return Err(A::Error::custom("duplicate cue alias name"));
    };
    slot.insert(map.next_value()?);
    Ok(())
}

struct Aliases;

impl<'de> Visitor<'de> for Aliases {
    type Value = CueAliases;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a map of unique cue aliases")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut aliases = CueAliases::new();
        while let Some(name) = map.next_key::<String>()? {
            add_alias(&mut aliases, name, &mut map)?;
        }
        Ok(aliases)
    }
}

fn read_aliases<'de, D: Deserializer<'de>>(deserializer: D) -> Result<CueAliases, D::Error> {
    deserializer.deserialize_map(Aliases)
}

#[must_use]
pub const fn cue_name(cue: CueId) -> &'static str {
    match cue {
        CueId::Footstep => "Footstep",
        CueId::PlainSpin => "Spin",
        CueId::SpinEnded => "EndSpin",
        CueId::Land => "Land",
        CueId::Beam => "Beam",
        CueId::SamusSilence => "SamusSilence",
        CueId::BackgroundSilence => "BackgroundSilence",
        CueId::Door => "Door",
        CueId::ShaftExplosion => "ShaftExplosion",
        CueId::SpaceJump => "SpaceJump",
        CueId::ScrewAttack => "ScrewAttack",
        CueId::ScrewAttackEnded => "ScrewAttackEnded",
        CueId::ContactSilence => "ContactSilence",
        CueId::Boosting => "Boosting",
        CueId::Hurt => "Hurt",
        CueId::HardLand => "HardLand",
        CueId::LowEnergyWarning => "LowEnergyWarning",
        CueId::BeamImpact => "BeamImpact",
        CueId::MenuCursor => "MenuCursor",
        CueId::FileChosen => "FileChosen",
        CueId::MenuSelected => "MenuSelected",
        CueId::ItemSwitchClick => "ItemSwitchClick",
        CueId::IntroClick => "IntroClick",
        CueId::DiscoveryHatch => "DiscoveryHatch",
        CueId::DiscoveryCry => "DiscoveryCry",
        CueId::RidleyRoar => "RidleyRoar",
        CueId::CeresBabyCry => "CeresBabyCry",
        CueId::TailSwish => "TailSwish",
        CueId::RidleyGetaway => "RidleyGetaway",
        CueId::WarningStroke => "WarningStroke",
        CueId::BlockCrumbles => "BlockCrumbles",
        CueId::BlockBreaksOnContact => "BlockBreaksOnContact",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CueAlias {
    pub group: SoundGroup,
    pub byte: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cue_alias_keys_encode_as_registry_names() {
        let alias = CueAlias {
            group: SoundGroup::Contact,
            byte: 1,
        };
        let aliases = CueAliases::from([(cue_name(CueId::Land).to_owned(), alias)]);
        let decoded = canonical::from_bytes::<BTreeMap<String, CueAlias>>(
            &canonical::try_to_bytes(&aliases).unwrap(),
        );
        assert_eq!(
            decoded.unwrap(),
            BTreeMap::from([("Land".to_owned(), alias)])
        );
    }

    #[test]
    fn resident_audio_refuses_identical_and_conflicting_alias_declarations() {
        let alias = |byte| CueAlias {
            group: SoundGroup::Contact,
            byte,
        };
        let audio = ResidentAudio {
            content: Content {
                effect_bank: EffectBank::new([]).unwrap(),
                effects: BTreeMap::new(),
                tracks: Vec::new(),
            },
            music_reply: ResidentMusicReply {
                identity: String::new(),
                original_byte: 0,
            },
            echo_delay: 0,
            instruments: Vec::new(),
            samples: Vec::new(),
            aliases: CueAliases::from([("Land".to_owned(), alias(1))]),
        };
        let wire = |rows: &[(&str, CueAlias)]| {
            canonical::try_to_bytes(&(
                &audio.content,
                &audio.music_reply,
                audio.echo_delay,
                &audio.instruments,
                &audio.samples,
                rows,
            ))
            .unwrap()
        };
        let single = wire(&[("Land", alias(1))]);
        assert_eq!(canonical::try_to_bytes(&audio).unwrap(), single);
        assert_eq!(
            canonical::from_bytes::<ResidentAudio>(&single).as_ref(),
            Ok(&audio)
        );
        for (first, second) in [(1, 1), (1, 2), (2, 1)] {
            let repeated = wire(&[("Land", alias(first)), ("Land", alias(second))]);
            assert_eq!(
                canonical::from_bytes::<ResidentAudio>(&repeated),
                Err(canonical::DecodeError::Refused)
            );
        }
    }
}
