use std::collections::{BTreeMap, VecDeque};
use std::num::NonZeroU8;

use serde::{Deserialize, de::IntoDeserializer, de::value};
use sound::{CueId, EffectClip, SenderProgress};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String")]
pub(crate) struct Cue(CueId);

impl Cue {
    pub(crate) const fn id(self) -> CueId {
        let Self(id) = self;
        id
    }
}

impl TryFrom<String> for Cue {
    type Error = value::Error;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        match name.as_str() {
            "Spin" => Ok(Self(CueId::PlainSpin)),
            "EndSpin" => Ok(Self(CueId::SpinEnded)),
            label => CueId::deserialize(label.into_deserializer()).map(Self),
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(from = "VecDeque<Cue>")]
pub(crate) struct Queue(VecDeque<CueId>);

impl Queue {
    pub(crate) const fn cues(&self) -> &VecDeque<CueId> {
        let Self(cues) = self;
        cues
    }

    pub(crate) fn into_cues(self) -> VecDeque<CueId> {
        let Self(cues) = self;
        cues
    }
}

impl From<VecDeque<Cue>> for Queue {
    fn from(queue: VecDeque<Cue>) -> Self {
        Self(queue.into_iter().map(Cue::id).collect())
    }
}

#[derive(Clone, Copy, Deserialize)]
pub(crate) enum Progress {
    Ready,
    AwaitCue(Cue),
    ClearDelay(NonZeroU8),
    AwaitClear,
    ResetDelay(NonZeroU8),
    AwaitInterruptedClear,
}

impl From<Progress> for SenderProgress {
    fn from(progress: Progress) -> Self {
        match progress {
            Progress::Ready => Self::Ready,
            Progress::AwaitCue(cue) => Self::AwaitCue(cue.id()),
            Progress::ClearDelay(turns) => Self::ClearDelay(turns),
            Progress::AwaitClear => Self::AwaitClear,
            Progress::ResetDelay(turns) => Self::ResetDelay(turns),
            Progress::AwaitInterruptedClear => Self::AwaitInterruptedClear,
        }
    }
}

#[derive(Deserialize)]
#[serde(from = "BTreeMap<Cue, EffectClip>")]
pub(crate) struct Clips(BTreeMap<CueId, EffectClip>);

impl Clips {
    pub(crate) const fn by_cue(&self) -> &BTreeMap<CueId, EffectClip> {
        let Self(clips) = self;
        clips
    }
}

impl From<BTreeMap<Cue, EffectClip>> for Clips {
    fn from(clips: BTreeMap<Cue, EffectClip>) -> Self {
        Self(
            clips
                .into_iter()
                .map(|(cue, clip)| (cue.id(), clip))
                .collect(),
        )
    }
}
