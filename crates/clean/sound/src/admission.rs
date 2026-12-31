use crate::audio::{
    Content, CueId, EffectClip, EffectPartContent, EffectPitch, EffectSpan, EffectVoiceId,
    GroupState, LivePart, MusicEvent, PartState, PitchMotion, Playback, ResidentMusicReply,
    SongMix, SongState, SoundGroup, State, TrackContent, TrackPosition, TrackState,
};
use crate::effects::{AdmittedGroup, PlayingPart};
use crate::music::{AdmittedSong, AdmittedTrack, fractional};
use crate::refusal::Inadmissible;
use crate::sender::SenderCheckpoint;
use enum_map::EnumMap;
use std::collections::BTreeSet;
const MOST_ECHO_LEVEL: u8 = 127;
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Admission {
    pub timbres: usize,
    pub echo_delay: u8,
}
impl Admission {
    pub fn content(self, content: &Content) -> Result<(), Inadmissible> {
        self.content_tracks(content)?;
        if content
            .effects
            .iter()
            .all(|(&cue, clip)| self.can_admit_effect(content, cue, clip))
        {
            Ok(())
        } else {
            Err(Inadmissible::EffectContent)
        }
    }
    fn content_tracks(self, content: &Content) -> Result<(), Inadmissible> {
        if content
            .tracks
            .iter()
            .all(|track| self.can_admit_track(track))
        {
            Ok(())
        } else {
            Err(Inadmissible::SongGraph)
        }
    }
    pub fn state(
        self,
        state: &State,
        content: &Content,
        resident: Option<&ResidentMusicReply>,
    ) -> Result<(), Inadmissible> {
        Self::resident(state, resident)?;
        self.content(content)?;
        self.check_saved_state(state, content)
    }

    pub(crate) fn check_saved_state(
        self,
        state: &State,
        content: &Content,
    ) -> Result<(), Inadmissible> {
        self.check_song(&state.song, &content.tracks)?;
        let _ = Self::driver(
            &state.sender,
            state.groups.clone(),
            &state.reservations,
            content,
        )?;
        Ok(())
    }

    pub(crate) fn resident(
        state: &State,
        resident: Option<&ResidentMusicReply>,
    ) -> Result<(), Inadmissible> {
        match resident {
            Some(reply) if reply != &state.resident_music_reply => Err(Inadmissible::ResidentReply),
            _ => Ok(()),
        }
    }

    pub(crate) fn driver(
        sender: &SenderCheckpoint,
        groups: EnumMap<SoundGroup, GroupState>,
        reservations: &BTreeSet<EffectVoiceId>,
        content: &Content,
    ) -> Result<EnumMap<SoundGroup, AdmittedGroup>, Inadmissible> {
        sender
            .check_senders(&content.effect_bank)
            .map_err(|_| Inadmissible::SenderGroup)?;
        sender
            .check_lines(&content.effect_bank)
            .map_err(|_| Inadmissible::RequestFamily)?;
        let mut claims = VoiceClaims {
            reservations: reservations.clone(),
            voices: BTreeSet::new(),
        };
        groups.try_map(|group, saved| claims.admit(group, saved, content))
    }
    fn can_admit_track(self, track: &TrackContent) -> bool {
        let first_boundary = track
            .phrases
            .first()
            .into_iter()
            .flatten()
            .find_map(boundary);
        matches!(first_boundary, Some(event) if is_note(event))
            && track
                .phrases
                .iter()
                .enumerate()
                .all(|(phrase, events)| self.can_admit_phrase(track, phrase, events))
    }
    fn can_admit_phrase(self, track: &TrackContent, phrase: usize, events: &[MusicEvent]) -> bool {
        (phrase == 0 || events.iter().any(is_note))
            && matches!(events.last(), Some(MusicEvent::Complete))
            && events
                .array_windows()
                .all(|pair| self.can_admit_pair(track, phrase, pair))
    }
    fn can_admit_pair(self, track: &TrackContent, phrase: usize, pair: &[MusicEvent; 2]) -> bool {
        let [event, next] = pair;
        self.can_admit_event(event) && is_placed(track, phrase, event, Some(next))
    }
    fn has_timbre(self, crate::audio::TimbreId(id): crate::audio::TimbreId) -> bool {
        usize::from(id) < self.timbres
    }

    fn can_admit_event(self, event: &MusicEvent) -> bool {
        match event {
            &MusicEvent::Timbre(timbre) => self.has_timbre(timbre),
            &MusicEvent::EchoMix { left, right, .. } => {
                left <= MOST_ECHO_LEVEL && right <= MOST_ECHO_LEVEL
            }
            &MusicEvent::EchoSpace {
                delay,
                feedback,
                filter,
            } => delay == self.echo_delay && feedback <= MOST_ECHO_LEVEL && filter == 0,
            MusicEvent::Timing { .. }
            | MusicEvent::Tone(_)
            | MusicEvent::Sustain
            | MusicEvent::Loudness(_)
            | MusicEvent::Ramp { .. }
            | MusicEvent::MasterLoudness(_)
            | MusicEvent::Offset(_)
            | MusicEvent::Percussion(_)
            | MusicEvent::Repeat { .. }
            | MusicEvent::Complete => true,
        }
    }
    fn can_admit_effect(self, content: &Content, cue: CueId, clip: &EffectClip) -> bool {
        matches!(content.effect_bank.queue(cue), Ok(group) if self.can_admit_clip(group, clip))
    }
    fn can_admit_clip(self, group: SoundGroup, clip: &EffectClip) -> bool {
        !clip.parts.is_empty()
            && clip.parts.len() <= most_parts(group)
            && clip.parts.iter().all(|part| self.can_admit_part(part))
    }
    fn can_admit_part(self, part: &EffectPartContent) -> bool {
        !part.spans.is_empty()
            && !matches!(part.loop_start, Some(start) if start >= part.spans.len())
            && part.spans.iter().all(|span| self.can_admit_span(span))
    }
    fn can_admit_span(self, span: &EffectSpan) -> bool {
        self.has_timbre(span.timbre) && can_move_pitch(span.pitch, span.motion.as_ref())
    }
    pub(crate) fn song(
        self,
        song: SongState,
        content: &[TrackContent],
    ) -> Result<AdmittedSong, Inadmissible> {
        self.check_mix(&song.mix)?;
        let mut graphs = content.iter();
        let tracks = song
            .tracks
            .into_iter()
            .map(|state| self.admit_track(state, graphs.next()))
            .collect::<Result<Vec<AdmittedTrack>, Inadmissible>>()?;
        match graphs.next() {
            None => Ok(AdmittedSong {
                tracks,
                mix: song.mix,
            }),
            Some(_) => Err(Inadmissible::SavedSong),
        }
    }

    fn check_song(self, song: &SongState, content: &[TrackContent]) -> Result<(), Inadmissible> {
        let _ = self.song(song.clone(), content)?;
        Ok(())
    }

    fn admit_track(
        self,
        state: TrackState,
        next: Option<&TrackContent>,
    ) -> Result<AdmittedTrack, Inadmissible> {
        let graph = next.ok_or(Inadmissible::SavedSong)?;
        self.check_track(&state, graph)?;
        Ok(AdmittedTrack {
            state,
            graph: graph.clone(),
        })
    }
    fn check_track(self, track: &TrackState, graph: &TrackContent) -> Result<(), Inadmissible> {
        if !self.has_timbre(track.timbre) || !is_positioned(track.position, graph) {
            Err(Inadmissible::SavedSong)
        } else {
            Ok(())
        }
    }

    fn check_mix(self, mix: &SongMix) -> Result<(), Inadmissible> {
        let maximum = fractional(MOST_ECHO_LEVEL);
        if mix.echo_delay == self.echo_delay
            && mix.feedback <= MOST_ECHO_LEVEL
            && mix.filter == 0
            && mix.echo_left <= maximum
            && mix.echo_right <= maximum
        {
            Ok(())
        } else {
            Err(Inadmissible::SavedSong)
        }
    }
}
struct VoiceClaims {
    reservations: BTreeSet<EffectVoiceId>,
    voices: BTreeSet<EffectVoiceId>,
}
impl VoiceClaims {
    fn admit(
        &mut self,
        group: SoundGroup,
        saved: GroupState,
        content: &Content,
    ) -> Result<AdmittedGroup, Inadmissible> {
        admit_requests(group, &saved, content)?;
        let admitted = AdmittedGroup::restore(saved, &content.effects)?;
        admit_live_parts(admitted.active(), &self.reservations, &mut self.voices)?;
        Ok(admitted)
    }
}
const fn boundary(event: &MusicEvent) -> Option<&MusicEvent> {
    match event {
        MusicEvent::Tone(_)
        | MusicEvent::Sustain
        | MusicEvent::Repeat { .. }
        | MusicEvent::Complete => Some(event),
        MusicEvent::Timing { .. }
        | MusicEvent::Timbre(_)
        | MusicEvent::Loudness(_)
        | MusicEvent::Ramp { .. }
        | MusicEvent::MasterLoudness(_)
        | MusicEvent::Offset(_)
        | MusicEvent::EchoMix { .. }
        | MusicEvent::EchoSpace { .. }
        | MusicEvent::Percussion(_) => None,
    }
}
const fn is_note(event: &MusicEvent) -> bool {
    matches!(event, MusicEvent::Tone(_) | MusicEvent::Sustain)
}
const fn is_placed(
    track: &TrackContent,
    phrase: usize,
    event: &MusicEvent,
    next: Option<&MusicEvent>,
) -> bool {
    match event {
        MusicEvent::Complete => next.is_none(),
        MusicEvent::Timing { .. } => matches!(next, Some(after) if is_note(after)),
        &MusicEvent::Repeat { phrase: target, .. } => {
            phrase == 0 && target > 0 && target < track.phrases.len()
        }
        MusicEvent::Tone(_)
        | MusicEvent::Sustain
        | MusicEvent::Loudness(_)
        | MusicEvent::Ramp { .. }
        | MusicEvent::MasterLoudness(_)
        | MusicEvent::Timbre(_)
        | MusicEvent::Offset(_)
        | MusicEvent::Percussion(_)
        | MusicEvent::EchoMix { .. }
        | MusicEvent::EchoSpace { .. } => true,
    }
}
fn is_positioned(position: TrackPosition, graph: &TrackContent) -> bool {
    match position {
        TrackPosition::Root { .. } => graph.event_at(position).is_some(),
        TrackPosition::Repeated {
            phrase,
            continuation,
            remaining,
            ..
        } => {
            let entered = continuation
                .checked_sub(1)
                .and_then(|before| graph.event(0, before));
            phrase > 0
                && graph.event_at(position).is_some()
                && matches!(entered, Some(&MusicEvent::Repeat { phrase: target, count })
                    if target == phrase && remaining <= count)
                && graph.event(0, continuation).is_some()
        }
    }
}
const fn most_parts(group: SoundGroup) -> usize {
    match group {
        SoundGroup::Action | SoundGroup::Ambient => 1,
        SoundGroup::Contact => 2,
    }
}

impl GroupState {
    #[must_use]
    pub fn idle(group: SoundGroup) -> Self {
        let parts = most_parts(group);
        Self {
            history: Vec::from_iter(std::iter::repeat_n(crate::ReleaseMemory::Inactive, parts)),
            handled: crate::Request::Absent,
            staged: crate::Request::Absent,
            reply: crate::Request::Absent,
            playback: Playback::Empty,
        }
    }
}

const fn admit_history(group: SoundGroup, saved: &GroupState) -> Result<(), Inadmissible> {
    if saved.history.len() == most_parts(group) {
        Ok(())
    } else {
        Err(Inadmissible::EffectHistory)
    }
}
fn admit_requests(
    group: SoundGroup,
    saved: &GroupState,
    content: &Content,
) -> Result<(), Inadmissible> {
    admit_history(group, saved)?;
    for request in [saved.handled, saved.staged, saved.reply] {
        request
            .check(&content.effect_bank, group)
            .map_err(|_| Inadmissible::RequestFamily)?;
    }
    match &saved.playback {
        Playback::Empty => Ok(()),
        &Playback::Prepared { cue } => content
            .effect_bank
            .require_group(group, cue)
            .map_err(|_| Inadmissible::PreparedCue),
        &Playback::Active { cue, .. } => {
            if content.effects.contains_key(&cue) {
                content
                    .effect_bank
                    .require_group(group, cue)
                    .map_err(|_| Inadmissible::LivePartShape)
            } else {
                Err(Inadmissible::LiveCue)
            }
        }
    }
}
const fn can_move_pitch(pitch: EffectPitch, motion: Option<&PitchMotion>) -> bool {
    !matches!(motion, Some(slide) if slide.target.get() <= pitch.get())
}

fn admit_live_parts(
    parts: &[PlayingPart],
    reservations: &BTreeSet<EffectVoiceId>,
    voices: &mut BTreeSet<EffectVoiceId>,
) -> Result<(), Inadmissible> {
    let _ = parts
        .iter()
        .try_fold(None, |previous, part| match &part.state {
            PartState::Live(live) => admit_live_part(previous, part, live, voices)
                .and_then(|voice| unreserved(voice, reservations))
                .map(Some),
            PartState::Finished => Ok(previous),
        })?;
    Ok(())
}

fn admit_live_part(
    previous: Option<EffectVoiceId>,
    part: &PlayingPart,
    live: &LivePart,
    voices: &mut BTreeSet<EffectVoiceId>,
) -> Result<EffectVoiceId, Inadmissible> {
    match previous {
        Some(voice) if voice.number() <= live.voice.number() => Err(Inadmissible::VoiceOrder),
        _ => admit_live_voice(part, live, voices),
    }
}

fn admit_live_voice(
    part: &PlayingPart,
    live: &LivePart,
    voices: &mut BTreeSet<EffectVoiceId>,
) -> Result<EffectVoiceId, Inadmissible> {
    if live.cursor > part.graph.spans.len()
        || !can_move_pitch(live.pitch, live.motion.as_ref())
        || !voices.insert(live.voice)
    {
        Err(Inadmissible::LivePart)
    } else {
        Ok(live.voice)
    }
}

fn unreserved(
    voice: EffectVoiceId,
    reservations: &BTreeSet<EffectVoiceId>,
) -> Result<EffectVoiceId, Inadmissible> {
    if reservations.contains(&voice) {
        Err(Inadmissible::LivePart)
    } else {
        Ok(voice)
    }
}
