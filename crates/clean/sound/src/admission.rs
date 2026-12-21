use crate::audio::{
    Content, EffectClip, EffectPartContent, EffectVoiceId, GroupState, MusicEvent, PartState,
    Playback, ResidentMusicReply, SongMix, SongState, SoundGroup, State, TrackContent,
    TrackPosition, TrackState,
};
use crate::effects::{AdmittedGroup, PlayingPart};
use crate::music::{AdmittedSong, AdmittedTrack, fractional};
use crate::sender::SenderCheckpoint;
use enum_map::EnumMap;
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
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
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
            .all(|(cue, clip)| self.admits_cue_clip(content, *cue, clip))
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
        Self::driver(
            &state.sender,
            state.groups.clone(),
            &state.reservations,
            content,
        )
        .map(drop)
    }

    pub(crate) fn resident(
        state: &State,
        resident: Option<&ResidentMusicReply>,
    ) -> Result<(), Inadmissible> {
        if let Some(reply) = resident
            && *reply != state.resident_music_reply
        {
            return Err(Inadmissible::ResidentReply);
        }
        Ok(())
    }

    pub(crate) fn driver<'a>(
        sender: &SenderCheckpoint,
        groups: EnumMap<SoundGroup, GroupState>,
        reservations: &BTreeSet<EffectVoiceId>,
        content: &'a Content,
    ) -> Result<EnumMap<SoundGroup, AdmittedGroup<'a>>, Inadmissible> {
        sender
            .check_senders(&content.effect_bank)
            .map_err(|_| Inadmissible::SenderGroup)?;
        sender
            .check_lines(&content.effect_bank)
            .map_err(|_| Inadmissible::RequestFamily)?;
        let mut voices = BTreeSet::new();
        groups.try_map(|group, saved| {
            admit_requests(group, &saved, content)?;
            let admitted = AdmittedGroup::restore(saved, &content.effects)?;
            admit_live_parts(admitted.active(), reservations, &mut voices)?;
            Ok(admitted)
        })
    }
    fn admits_track(self, track: &TrackContent) -> bool {
        let first_boundary = track.phrases.first().into_iter().flatten().find(|event| {
            sounds(event) || matches!(event, MusicEvent::Repeat { .. } | MusicEvent::Complete)
        });
        matches!(first_boundary, Some(event) if sounds(event))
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
                let next = events.get(cursor.saturating_add(1));
                self.admits_event(event) && is_placed(track, phrase, event, next)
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
    fn admits_cue_clip(self, content: &Content, cue: crate::CueId, clip: &EffectClip) -> bool {
        let Ok(group) = content.effect_bank.queue(cue) else {
            return false;
        };
        self.admits_clip(group, clip)
    }
    fn admits_clip(self, group: SoundGroup, clip: &EffectClip) -> bool {
        !clip.parts.is_empty()
            && clip.parts.len() <= most_parts(group)
            && clip.parts.iter().all(|part| self.admits_part(part))
    }
    fn admits_part(self, part: &EffectPartContent) -> bool {
        !part.spans.is_empty()
            && !matches!(part.loop_start, Some(start) if start >= part.spans.len())
            && part.spans.iter().all(|span| {
                usize::from(span.timbre.0) < self.timbres
                    && !matches!(&span.motion, Some(motion)
                        if motion.target.get() <= span.pitch.get())
            })
    }
    pub(crate) fn song(
        self,
        song: SongState,
        content: &[TrackContent],
    ) -> Result<AdmittedSong<'_>, Inadmissible> {
        let mut tracks = Vec::with_capacity(content.len());
        self.match_tracks((song.tracks, &song.mix), content, |state, graph| {
            tracks.push(AdmittedTrack { state, graph });
        })?;
        Ok(AdmittedSong {
            tracks,
            mix: song.mix,
        })
    }

    fn check_song(self, song: &SongState, content: &[TrackContent]) -> Result<(), Inadmissible> {
        self.match_tracks((&song.tracks, &song.mix), content, |_, _| {})
    }

    fn match_tracks<'a, T: std::borrow::Borrow<TrackState>>(
        self,
        (states, mix): (impl IntoIterator<Item = T>, &SongMix),
        graphs: &'a [TrackContent],
        mut accept: impl FnMut(T, &'a TrackContent),
    ) -> Result<(), Inadmissible> {
        if !self.admits_mix(mix) {
            return Err(Inadmissible::SavedSong);
        }
        let mut graphs = graphs.iter();
        for state in states {
            let graph = graphs.next().ok_or(Inadmissible::SavedSong)?;
            let track = state.borrow();
            if usize::from(track.timbre.0) >= self.timbres || !is_positioned(&track.position, graph)
            {
                return Err(Inadmissible::SavedSong);
            }
            accept(state, graph);
        }
        if graphs.next().is_some() {
            return Err(Inadmissible::SavedSong);
        }
        Ok(())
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
const fn is_placed(
    track: &TrackContent,
    phrase: usize,
    event: &MusicEvent,
    next: Option<&MusicEvent>,
) -> bool {
    match event {
        MusicEvent::Complete => next.is_none(),
        MusicEvent::Timing { .. } => matches!(next, Some(after) if sounds(after)),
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
                && matches!(entered, Some(MusicEvent::Repeat { phrase: target, count })
                    if target == phrase && remaining <= count)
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
fn admit_requests(
    group: SoundGroup,
    saved: &GroupState,
    content: &Content,
) -> Result<(), Inadmissible> {
    if saved.history.len() != most_parts(group) {
        return Err(Inadmissible::EffectHistory);
    }
    for request in [saved.handled, saved.staged, saved.reply] {
        request
            .check(&content.effect_bank, group)
            .map_err(|_| Inadmissible::RequestFamily)?;
    }
    match &saved.playback {
        Playback::Empty => Ok(()),
        Playback::Prepared { cue } => content
            .effect_bank
            .require_group(group, *cue)
            .map_err(|_| Inadmissible::PreparedCue),
        Playback::Active { cue, .. } => {
            if !content.effects.contains_key(cue) {
                return Err(Inadmissible::LiveCue);
            }
            content
                .effect_bank
                .require_group(group, *cue)
                .map_err(|_| Inadmissible::LivePartShape)
        }
    }
}
fn admit_live_parts(
    parts: &[PlayingPart<'_>],
    reservations: &BTreeSet<EffectVoiceId>,
    voices: &mut BTreeSet<EffectVoiceId>,
) -> Result<(), Inadmissible> {
    let mut previous = None;
    for part in parts {
        let PartState::Live(live) = &part.state else {
            continue;
        };
        if let Some(voice) = previous
            && voice >= live.voice
        {
            return Err(Inadmissible::VoiceOrder);
        }
        previous = Some(live.voice);
        if live.cursor > part.graph.spans.len()
            || matches!(&live.motion, Some(motion) if live.pitch.get() >= motion.target.get())
            || !voices.insert(live.voice)
            || reservations.contains(&live.voice)
        {
            return Err(Inadmissible::LivePart);
        }
    }
    Ok(())
}
