use crate::audio::{
    Content, CueId, EffectClip, EffectPartContent, EffectVoiceId, GroupState, MusicEvent,
    PartState, Playback, Request, ResidentMusicReply, SenderProgress, SongMix, SongState,
    SoundGroup, State, TrackContent, TrackPosition,
};
use crate::music::fractional;
use std::collections::BTreeSet;
const MOST_ECHO_LEVEL: u8 = 127;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inadmissible {
    ResidentReply,
    SongGraph,
    EffectContent,
    SavedSong,
    SenderGroup,
    EffectHistory,
    RequestFamily,
    PreparedCue,
    LiveCue,
    LivePartShape,
    VoiceOrder,
    LivePart,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Admission {
    pub timbres: usize,
    pub echo_delay: u8,
}
impl Admission {
    pub fn content(self, content: &Content) -> Result<(), Inadmissible> {
        if !content.tracks.iter().all(|track| self.admits_track(track)) {
            return Err(Inadmissible::SongGraph);
        }
        if !content
            .effects
            .iter()
            .all(|(cue, clip)| self.admits_clip(*cue, clip))
        {
            return Err(Inadmissible::EffectContent);
        }
        Ok(())
    }
    pub fn state(
        self,
        state: &State,
        content: &Content,
        resident: Option<&ResidentMusicReply>,
    ) -> Result<(), Inadmissible> {
        if resident.is_some_and(|reply| *reply != state.resident_music_reply) {
            return Err(Inadmissible::ResidentReply);
        }
        self.content(content)?;
        if !self.admits_song(&state.song, content) {
            return Err(Inadmissible::SavedSong);
        }
        if !state
            .senders
            .iter()
            .all(|(group, sender)| sends_own_cues(group, sender))
        {
            return Err(Inadmissible::SenderGroup);
        }
        let mut voices = BTreeSet::new();
        for (group, saved) in &state.groups {
            admit_requests(group, saved, state.request_lines[group], content)?;
            admit_playback(state, content, group, saved, &mut voices)?;
        }
        Ok(())
    }
    fn admits_track(self, track: &TrackContent) -> bool {
        let first_boundary = track.phrases.first().and_then(|root| {
            root.iter().find(|event| {
                sounds(event) || matches!(event, MusicEvent::Repeat { .. } | MusicEvent::Complete)
            })
        });
        first_boundary.is_some_and(sounds)
            && track
                .phrases
                .iter()
                .enumerate()
                .all(|(phrase, events)| self.admits_phrase(track, phrase, events))
    }
    fn admits_phrase(self, track: &TrackContent, phrase: usize, events: &[MusicEvent]) -> bool {
        (phrase == 0 || events.iter().any(sounds))
            && matches!(events.last(), Some(MusicEvent::Complete))
            && events.iter().enumerate().all(|(cursor, event)| {
                self.admits_event(event) && is_placed(track, phrase, events, cursor, event)
            })
    }
    fn admits_event(self, event: &MusicEvent) -> bool {
        match event {
            MusicEvent::Timbre(timbre) => usize::from(timbre.0) < self.timbres,
            MusicEvent::EchoMix { left, right, .. } => {
                *left <= MOST_ECHO_LEVEL && *right <= MOST_ECHO_LEVEL
            }
            MusicEvent::EchoSpace {
                delay,
                feedback,
                filter,
            } => *delay == self.echo_delay && *feedback <= MOST_ECHO_LEVEL && *filter == 0,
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
    fn admits_clip(self, cue: CueId, clip: &EffectClip) -> bool {
        !clip.parts.is_empty()
            && clip.parts.len() <= most_parts(cue.group())
            && clip.parts.iter().all(|part| self.admits_part(part))
    }
    fn admits_part(self, part: &EffectPartContent) -> bool {
        !part.spans.is_empty()
            && part.loop_start.is_none_or(|start| start < part.spans.len())
            && part.spans.iter().all(|span| {
                usize::from(span.timbre.0) < self.timbres
                    && span
                        .motion
                        .as_ref()
                        .is_none_or(|motion| motion.target.get() > span.pitch.get())
            })
    }
    fn admits_song(self, song: &SongState, content: &Content) -> bool {
        song.tracks.len() == content.tracks.len()
            && self.admits_mix(&song.mix)
            && song
                .tracks
                .iter()
                .zip(&content.tracks)
                .all(|(track, graph)| {
                    usize::from(track.timbre.0) < self.timbres
                        && is_positioned(&track.position, graph)
                })
    }
    fn admits_mix(self, mix: &SongMix) -> bool {
        mix.echo_delay == self.echo_delay
            && mix.feedback <= MOST_ECHO_LEVEL
            && mix.filter == 0
            && mix.echo_left <= fractional(MOST_ECHO_LEVEL)
            && mix.echo_right <= fractional(MOST_ECHO_LEVEL)
    }
}
const fn sounds(event: &MusicEvent) -> bool {
    matches!(event, MusicEvent::Tone(_) | MusicEvent::Sustain)
}
fn is_placed(
    track: &TrackContent,
    phrase: usize,
    events: &[MusicEvent],
    cursor: usize,
    event: &MusicEvent,
) -> bool {
    let next = cursor.saturating_add(1);
    match event {
        MusicEvent::Complete => next == events.len(),
        MusicEvent::Timing { .. } => events.get(next).is_some_and(sounds),
        MusicEvent::Repeat { phrase: target, .. } => {
            phrase == 0 && *target > 0 && *target < track.phrases.len()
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
fn is_positioned(position: &TrackPosition, graph: &TrackContent) -> bool {
    let event = |phrase: usize, cursor: usize| {
        graph
            .phrases
            .get(phrase)
            .and_then(|events| events.get(cursor))
    };
    match position {
        TrackPosition::Root { cursor } => event(0, *cursor).is_some(),
        TrackPosition::Repeated {
            phrase,
            cursor,
            continuation,
            remaining,
        } => {
            let entered = continuation
                .checked_sub(1)
                .and_then(|before| event(0, before));
            *phrase > 0
                && event(*phrase, *cursor).is_some()
                && entered.is_some_and(|entry| {
                    matches!(entry, MusicEvent::Repeat { phrase: target, count }
                        if target == phrase && remaining <= count)
                })
                && event(0, *continuation).is_some()
        }
    }
}
const fn most_parts(group: SoundGroup) -> usize {
    match group {
        SoundGroup::Action | SoundGroup::Ambient => 1,
        SoundGroup::Contact => 2,
    }
}
fn sends_own_cues(group: SoundGroup, sender: &crate::audio::SenderState) -> bool {
    let awaits_own = match sender.progress {
        SenderProgress::AwaitCue(cue) => cue.group() == group,
        SenderProgress::Ready
        | SenderProgress::ClearDelay(_)
        | SenderProgress::AwaitClear
        | SenderProgress::ResetDelay(_) => true,
    };
    awaits_own && sender.queue.cues().iter().all(|cue| cue.group() == group)
}
fn plays(content: &Content, group: SoundGroup, cue: CueId) -> bool {
    cue.group() == group && content.effects.contains_key(&cue)
}
fn admit_requests(
    group: SoundGroup,
    saved: &GroupState,
    line: Request,
    content: &Content,
) -> Result<(), Inadmissible> {
    if saved.history.len() != most_parts(group) {
        return Err(Inadmissible::EffectHistory);
    }
    let admitted = [saved.handled, saved.staged, saved.reply, line]
        .into_iter()
        .all(|request| match request {
            Request::Absent => true,
            Request::Cue(cue) => plays(content, group, cue),
        });
    if admitted {
        Ok(())
    } else {
        Err(Inadmissible::RequestFamily)
    }
}
fn admit_playback(
    state: &State,
    content: &Content,
    group: SoundGroup,
    saved: &GroupState,
    voices: &mut BTreeSet<EffectVoiceId>,
) -> Result<(), Inadmissible> {
    match &saved.playback {
        Playback::Empty => Ok(()),
        Playback::Prepared { cue } => {
            if plays(content, group, *cue) {
                Ok(())
            } else {
                Err(Inadmissible::PreparedCue)
            }
        }
        Playback::Active { cue, parts } => {
            let clip = content.effects.get(cue).ok_or(Inadmissible::LiveCue)?;
            if cue.group() != group
                || parts.len() != clip.parts.len()
                || parts.len() > saved.history.len()
            {
                return Err(Inadmissible::LivePartShape);
            }
            admit_live_parts(parts, clip, &state.reservations, voices)
        }
    }
}
fn admit_live_parts(
    parts: &[PartState],
    clip: &EffectClip,
    reservations: &BTreeSet<EffectVoiceId>,
    voices: &mut BTreeSet<EffectVoiceId>,
) -> Result<(), Inadmissible> {
    let mut previous = None;
    for (state, part) in parts.iter().zip(&clip.parts) {
        let PartState::Live(live) = state else {
            continue;
        };
        if previous.is_some_and(|voice| voice >= live.voice) {
            return Err(Inadmissible::VoiceOrder);
        }
        previous = Some(live.voice);
        if live.cursor > part.spans.len()
            || live
                .motion
                .as_ref()
                .is_some_and(|motion| live.pitch.get() >= motion.target.get())
            || !voices.insert(live.voice)
            || reservations.contains(&live.voice)
        {
            return Err(Inadmissible::LivePart);
        }
    }
    Ok(())
}
