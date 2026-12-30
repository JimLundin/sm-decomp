use serde::Deserializer;
use serde::de::{MapAccess, Visitor};
use std::collections::BTreeMap;
use std::collections::btree_map::{Entry, VacantEntry};
use std::fmt;

pub use sound::audio::{
    Articulation, Content, CueAllowance, CueId, EffectClip, EffectPartContent, EffectPitch,
    EffectSpan, EffectTurns, EffectVoiceId, MusicEvent, MusicTurns, MusicalPitch, PitchMotion,
    PitchOffset, ResidentMusicReply, SoundGroup, TimbreId, TrackContent, VoiceId,
};
pub use sound::{EffectBank, EffectBankRow, EffectOccasion, EffectOffer};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "SavedResidentAudio")]
pub struct ResidentAudio {
    pub content: Content,
    pub music_reply: ResidentMusicReply,
    pub echo_delay: u8,
    pub instruments: Vec<Instrument>,
    pub samples: Vec<SampleSource>,
    pub aliases: CueAliases,
}

#[derive(serde::Deserialize)]
struct SavedResidentAudio {
    content: Content,
    music_reply: ResidentMusicReply,
    echo_delay: u8,
    instruments: Vec<Instrument>,
    samples: Vec<SampleSource>,
    aliases: UniqueAliases,
}

impl From<SavedResidentAudio> for ResidentAudio {
    fn from(
        SavedResidentAudio {
            content,
            music_reply,
            echo_delay,
            instruments,
            samples,
            aliases: UniqueAliases(aliases),
        }: SavedResidentAudio,
    ) -> Self {
        Self {
            content,
            music_reply,
            echo_delay,
            instruments,
            samples,
            aliases,
        }
    }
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
    pub(super) fn validate(&self) -> Result<(), super::InvalidContent> {
        self.fits().map_err(|_| super::InvalidContent::Audio)?;
        ::sound::Admission {
            timbres: self.instruments.len(),
            echo_delay: self.echo_delay,
        }
        .content(&self.content)
        .map_err(|_| super::InvalidContent::Audio)?;
        Ok(())
    }

    pub fn fits(&self) -> Result<(), Unfit> {
        if self.echo_delay > MOST_ECHO_DELAY
            || self.content.tracks.len() != 2
            || self.content.effects.len() != RESIDENT_CUES
            || self.aliases.len() != RESIDENT_CUES
            || self.instruments.is_empty()
            || self
                .instruments
                .iter()
                .any(|instrument| self.samples.get(instrument.sample.index()).is_none())
            || self.samples.iter().any(is_invalid_sample)
        {
            Err(Unfit::Resources)
        } else {
            check_aliases(&self.content, &self.aliases)
        }
    }
}

fn check_aliases(content: &Content, aliases: &CueAliases) -> Result<(), Unfit> {
    let ports = content
        .effects
        .keys()
        .map(|&cue| alias_port(content, aliases, cue))
        .collect::<Result<Vec<CueAlias>, Unfit>>()?;
    if has_repeated_port(&ports) {
        Err(Unfit::CueAliases)
    } else {
        Ok(())
    }
}

fn alias_port(content: &Content, aliases: &CueAliases, cue: CueId) -> Result<CueAlias, Unfit> {
    let alias = aliases
        .get(cue_name(cue))
        .copied()
        .ok_or(Unfit::CueAliases)?;
    if alias.byte == 0 || content.effect_bank.queue(cue) != Ok(alias.group) {
        Err(Unfit::CueAliases)
    } else {
        Ok(alias)
    }
}

fn has_repeated_port(ports: &[CueAlias]) -> bool {
    ports
        .iter()
        .enumerate()
        .any(|(seen, port)| ports.iter().take(seen).any(|earlier| earlier == port))
}

const fn is_invalid_sample(sample: &SampleSource) -> bool {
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

impl SampleId {
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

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

fn unused_alias<E: serde::de::Error>(
    entry: Entry<'_, String, CueAlias>,
) -> Result<VacantEntry<'_, String, CueAlias>, E> {
    match entry {
        Entry::Vacant(slot) => Ok(slot),
        Entry::Occupied(_) => Err(E::custom("duplicate cue alias name")),
    }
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
            let _ = unused_alias::<A::Error>(aliases.entry(name))?.insert(map.next_value()?);
        }
        Ok(aliases)
    }
}

struct UniqueAliases(CueAliases);

impl<'de> serde::Deserialize<'de> for UniqueAliases {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Aliases).map(Self)
    }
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
        CueId::BlockBreaks => "BlockBreaksOnContact",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct CueAlias {
    pub group: SoundGroup,
    pub byte: u8,
}

#[cfg(test)]
mod tests;
