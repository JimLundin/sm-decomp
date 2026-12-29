use crate::audio::{
    CueId, EffectClip, EffectPartContent, EffectSpan, EffectVoiceId, GroupState, LivePart,
    PartState, Playback, ReleaseMemory, Request, VoiceId, count_down,
};
use crate::pitch::EffectPitch;
use crate::refusal::Inadmissible;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;
use types::bounded::{Bounded, Carry};
#[derive(Clone, Copy, Default)]
pub(crate) struct OccupiedVoices {
    bits: u8,
}

impl OccupiedVoices {
    pub(crate) const fn adding(self, voice: EffectVoiceId) -> Self {
        Self {
            bits: self.bits | voice_bit(voice),
        }
    }

    const fn has(self, voice: EffectVoiceId) -> bool {
        self.bits & voice_bit(voice) != 0
    }
}

const fn voice_bit(voice: EffectVoiceId) -> u8 {
    match voice {
        EffectVoiceId::V7 => 0b10_0000,
        EffectVoiceId::V6 => 0b01_0000,
        EffectVoiceId::V5 => 0b00_1000,
        EffectVoiceId::V4 => 0b00_0100,
        EffectVoiceId::V3 => 0b00_0010,
        EffectVoiceId::V2 => 0b00_0001,
    }
}

const POOL: [EffectVoiceId; 6] = [
    EffectVoiceId::V7,
    EffectVoiceId::V6,
    EffectVoiceId::V5,
    EffectVoiceId::V4,
    EffectVoiceId::V3,
    EffectVoiceId::V2,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EffectTurnError {
    MissingClip(CueId),
    PartMismatch(CueId),
    InsufficientVoices(CueId),
}

#[derive(Clone, Debug)]
pub(crate) struct PlayingPart {
    pub state: PartState,
    pub graph: EffectPartContent,
    release: ReleaseMemory,
}

#[derive(Clone, Debug)]
enum Current {
    Empty,
    Prepared { cue: CueId },
    Active { cue: CueId, parts: Vec<PlayingPart> },
}

impl Current {
    fn releases(&self) -> Vec<ReleaseMemory> {
        match self {
            Self::Active { parts, .. } => parts.iter().map(|part| part.release).collect(),
            Self::Empty | Self::Prepared { .. } => Vec::new(),
        }
    }

    fn into_playback(self) -> Playback {
        match self {
            Self::Empty => Playback::Empty,
            Self::Prepared { cue, .. } => Playback::Prepared { cue },
            Self::Active { cue, parts } => Playback::Active {
                cue,
                parts: parts.into_iter().map(|part| part.state).collect(),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct AdmittedGroup {
    handled: Request,
    staged: Request,
    pub(crate) reply: Request,
    current: Current,
    dormant: Vec<ReleaseMemory>,
}

impl AdmittedGroup {
    pub(crate) fn restore(
        saved: GroupState,
        clips: &BTreeMap<CueId, EffectClip>,
    ) -> Result<Self, Inadmissible> {
        let GroupState {
            history,
            handled,
            staged,
            reply,
            playback,
        } = saved;
        let mut events = history.into_iter();
        let current = match playback {
            Playback::Empty => Current::Empty,
            Playback::Prepared { cue } => prepared(clips, cue)?,
            Playback::Active { cue, parts } => {
                let clip = clips.get(&cue).ok_or(Inadmissible::LiveCue)?;
                let paired = pair(parts, clip, &mut events).ok_or(Inadmissible::LivePartShape)?;
                Current::Active { cue, parts: paired }
            }
        };
        Ok(Self {
            handled,
            staged,
            reply,
            current,
            dormant: events.collect(),
        })
    }

    pub(crate) fn active(&self) -> &[PlayingPart] {
        match &self.current {
            Current::Active { parts, .. } => parts,
            Current::Empty | Current::Prepared { .. } => &[],
        }
    }

    pub(crate) fn owned_voices(&self) -> Vec<EffectVoiceId> {
        self.active()
            .iter()
            .filter_map(|part| match &part.state {
                PartState::Live(live) => Some(live.voice),
                PartState::Finished => None,
            })
            .collect()
    }

    fn is_protected(&self) -> bool {
        match &self.current {
            &Current::Prepared { cue } => cue == CueId::Door,
            &Current::Active { cue, .. } => cue == CueId::Door && !self.owned_voices().is_empty(),
            Current::Empty => false,
        }
    }

    fn prepare(
        &mut self,
        clips: &BTreeMap<CueId, EffectClip>,
        cue: CueId,
    ) -> Result<(), EffectTurnError> {
        if clips.contains_key(&cue) {
            let previous = core::mem::replace(&mut self.current, Current::Prepared { cue });
            self.dormant = [previous.releases(), core::mem::take(&mut self.dormant)].concat();
            Ok(())
        } else {
            Err(EffectTurnError::MissingClip(cue))
        }
    }

    pub(crate) fn turn(
        &mut self,
        clips: &BTreeMap<CueId, EffectClip>,
        occupied: OccupiedVoices,
        echo_voices: &mut BTreeSet<VoiceId>,
    ) -> Result<(), EffectTurnError> {
        match self.acknowledge_request() {
            Some(cue) => self.prepare(clips, cue),
            None => {
                self.activate(clips, occupied, echo_voices)?;
                self.advance_parts();
                Ok(())
            }
        }
    }

    fn acknowledge_request(&mut self) -> Option<CueId> {
        let previous = core::mem::replace(&mut self.handled, self.staged);
        let Request::Cue(cue) = self.staged else {
            return None;
        };
        if previous != self.staged && !self.is_protected() {
            Some(cue)
        } else {
            None
        }
    }

    fn advance_parts(&mut self) {
        match &mut self.current {
            Current::Active { parts, .. } => advance_all(parts),
            Current::Empty | Current::Prepared { .. } => {}
        }
    }

    pub(crate) const fn publish(&mut self, line: Request) {
        self.reply = self.handled;
        self.staged = line;
    }

    fn activate(
        &mut self,
        clips: &BTreeMap<CueId, EffectClip>,
        occupied: OccupiedVoices,
        echo_voices: &mut BTreeSet<VoiceId>,
    ) -> Result<(), EffectTurnError> {
        if let Current::Prepared { cue } = self.current {
            let clip = clips.get(&cue).ok_or(EffectTurnError::MissingClip(cue))?;
            let states = allocate(clip.parts.len(), occupied, echo_voices)
                .ok_or(EffectTurnError::InsufficientVoices(cue))?;
            let mut history = core::mem::take(&mut self.dormant).into_iter();
            let parts =
                pair(states, clip, &mut history).ok_or(EffectTurnError::PartMismatch(cue))?;
            self.dormant = history.collect();
            self.current = Current::Active { cue, parts };
        }
        Ok(())
    }
}

impl AdmittedGroup {
    pub(crate) fn into_state(self) -> GroupState {
        GroupState {
            history: [self.current.releases(), self.dormant].concat(),
            playback: self.current.into_playback(),
            handled: self.handled,
            staged: self.staged,
            reply: self.reply,
        }
    }
}

fn pair(
    states: Vec<PartState>,
    clip: &EffectClip,
    history: &mut std::vec::IntoIter<ReleaseMemory>,
) -> Option<Vec<PlayingPart>> {
    let mut graphs = clip.parts.iter();
    let parts = states
        .into_iter()
        .map(|state| play_part(state, &mut graphs, history))
        .collect::<Option<Vec<PlayingPart>>>()?;

    match graphs.next() {
        Some(_) => None,
        None => Some(parts),
    }
}

fn advance_all(parts: &mut [PlayingPart]) {
    for part in parts {
        part.advance();
    }
}

fn prepared(clips: &BTreeMap<CueId, EffectClip>, cue: CueId) -> Result<Current, Inadmissible> {
    if clips.contains_key(&cue) {
        Ok(Current::Prepared { cue })
    } else {
        Err(Inadmissible::PreparedCue)
    }
}

fn play_part(
    state: PartState,
    graphs: &mut core::slice::Iter<'_, EffectPartContent>,
    history: &mut std::vec::IntoIter<ReleaseMemory>,
) -> Option<PlayingPart> {
    Some(PlayingPart {
        state,
        graph: graphs.next()?.clone(),
        release: history.next()?,
    })
}

fn allocate(
    count: usize,
    occupied: OccupiedVoices,
    echo_voices: &mut BTreeSet<VoiceId>,
) -> Option<Vec<PartState>> {
    let voices = Vec::from_iter(
        POOL.into_iter()
            .filter(|&voice| !occupied.has(voice))
            .take(count),
    );
    if voices.len() == count {
        for &voice in &voices {
            let _ = echo_voices.remove(&VoiceId::Effect(voice));
        }
        Some(voices.into_iter().map(LivePart::preroll).collect())
    } else {
        None
    }
}

enum PartStep {
    KeepPart,
    WaitForRelease(NonZeroU8),
    NextSpan,
}

impl PlayingPart {
    fn advance(&mut self) {
        match &mut self.state {
            PartState::Live(live) => match live.step(self.release) {
                PartStep::KeepPart => {}
                PartStep::WaitForRelease(left) => self.release = ReleaseMemory::Active(left),
                PartStep::NextSpan => {
                    self.release = ReleaseMemory::Inactive;
                    let index = self.graph.span_index(live.cursor);
                    match self.graph.spans.get(index) {
                        Some(span) => live.start_span(index, span),
                        None => self.state = PartState::Finished,
                    }
                }
            },
            PartState::Finished => {}
        }
    }
}

impl EffectPartContent {
    fn span_index(&self, cursor: usize) -> usize {
        if cursor < self.spans.len() {
            cursor
        } else {
            self.loop_start.unwrap_or(cursor)
        }
    }
}

const MAX_FRACTION: u16 = u16::from_le_bytes([u8::MAX, 0]);

impl LivePart {
    const fn preroll(voice: EffectVoiceId) -> PartState {
        PartState::Live(Self {
            voice,
            cursor: 0,
            instruction: 1,
            pitch: EffectPitch::PRENOTE,
            fraction: 0,
            motion: None,
        })
    }

    fn step(&mut self, release: ReleaseMemory) -> PartStep {
        self.instruction = self.instruction.wrapping_sub(1);
        if self.instruction == 0 {
            self.release_step(release)
        } else {
            self.advance_pitch();
            PartStep::KeepPart
        }
    }

    const fn release_step(&mut self, release: ReleaseMemory) -> PartStep {
        match (&self.motion, release) {
            (None, ReleaseMemory::Inactive) => {
                self.instruction = 1;
                PartStep::WaitForRelease(NonZeroU8::MIN)
            }
            (None, ReleaseMemory::Active(count)) => match count_down(count) {
                Some(left) => PartStep::WaitForRelease(left),
                None => PartStep::NextSpan,
            },
            (Some(_), _) => PartStep::NextSpan,
        }
    }

    fn start_span(&mut self, index: usize, span: &EffectSpan) {
        self.cursor = index.saturating_add(1);
        self.instruction = span.duration.turns();
        self.pitch = span.pitch;
        self.fraction = 0;
        self.motion.clone_from(&span.motion);
        self.advance_pitch();
    }
    fn advance_pitch(&mut self) {
        if let Some(slide) = &self.motion {
            let before = Bounded::<u16, 0, MAX_FRACTION>::from_byte(self.fraction);
            let speed = Bounded::from_byte(slide.speed.get());
            let sum = before.add_with_overflow(speed);
            let [fraction, _] = sum.value.get().to_le_bytes();
            self.fraction = fraction;
            let semitones = match sum.carry {
                Carry::Clear => 0,
                Carry::Set => 1,
            };
            self.pitch = self.pitch.carry(semitones);
            self.motion = self
                .motion
                .take()
                .filter(|motion| self.pitch.get() < motion.target.get());
        }
    }
}

#[cfg(test)]
mod tests;
