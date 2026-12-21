#![cfg(test)]

mod offer_bank;
mod support;
use offer_bank::{opening_bank, opening_rows};
use serde::Deserialize;
use serde::de::value::{Error as NameError, StrDeserializer};
use sound::frame::{AudioPlayback, EffectCadence, FrameCadence, TurnCount};
use sound::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::num::NonZeroU8;
use support::records::*;
const ONE_EFFECT_TURN: FrameCadence = FrameCadence {
    effects: EffectCadence::AroundService {
        before: TurnCount::ZERO,
        after: TurnCount::ONE,
    },
    music: TurnCount::ZERO,
};
const SERVICE_ONLY: FrameCadence = FrameCadence {
    effects: EffectCadence::AroundService {
        before: TurnCount::ZERO,
        after: TurnCount::ZERO,
    },
    music: TurnCount::ZERO,
};
const NO_TURN: FrameCadence = FrameCadence {
    effects: EffectCadence::WithoutService(TurnCount::ZERO),
    music: TurnCount::ZERO,
};
const ONE_MUSIC_TURN: FrameCadence = FrameCadence {
    effects: EffectCadence::WithoutService(TurnCount::ZERO),
    music: TurnCount::ONE,
};
const fn nz(value: u8) -> NonZeroU8 {
    NonZeroU8::new(value).expect("positive fixture count")
}
const fn mp(value: u8) -> MusicalPitch {
    MusicalPitch::new(value).expect("admitted musical pitch")
}
const fn ep(value: u8) -> EffectPitch {
    EffectPitch::new(value).expect("admitted effect pitch")
}
fn transport_cue(name: &str) -> Result<CueId, NameError> {
    let cue = match name {
        "Spin" => "PlainSpin",
        name => name,
    };
    CueId::deserialize(StrDeserializer::<NameError>::new(cue))
}
fn named_cue(name: &str) -> CueId {
    transport_cue(name).expect(name)
}
fn cue_list<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<CueId>, D::Error> {
    Vec::<String>::deserialize(deserializer)?
        .iter()
        .map(|name| transport_cue(name).map_err(serde::de::Error::custom))
        .collect()
}
fn request_named(name: &str) -> Request {
    if name == "Absent" {
        Request::Absent
    } else {
        Request::Cue(named_cue(name))
    }
}
fn alias_cue(value: u8) -> CueId {
    match value {
        7 => CueId::PlainSpin,
        8 => CueId::ShaftExplosion,
        other => {
            assert_eq!(other, 9, "cue alias");
            CueId::SpinEnded
        }
    }
}
fn alias_request(value: u8) -> Request {
    if value == 0 {
        Request::Absent
    } else {
        Request::Cue(alias_cue(value))
    }
}
fn alias_queue(aliases: &[u8]) -> CueQueue {
    queue_of(aliases.iter().copied().map(alias_cue))
}
fn queue_of(cues: impl IntoIterator<Item = CueId>) -> CueQueue {
    CueQueue::try_from(cues.into_iter().collect::<VecDeque<_>>()).expect("at most fifteen cues")
}
fn effect_voice(value: u8) -> EffectVoiceId {
    match value {
        7 => EffectVoiceId::V7,
        6 => EffectVoiceId::V6,
        5 => EffectVoiceId::V5,
        4 => EffectVoiceId::V4,
        3 => EffectVoiceId::V3,
        _ => {
            assert_eq!(value, 2, "effect voice alias");
            EffectVoiceId::V2
        }
    }
}
fn voice(value: u8) -> VoiceId {
    match value {
        0 => VoiceId::FirstMusic,
        1 => VoiceId::SecondMusic,
        _ => VoiceId::Effect(effect_voice(value)),
    }
}
fn voices(aliases: &[u8]) -> BTreeSet<VoiceId> {
    aliases.iter().copied().map(voice).collect()
}
fn effect_voices(aliases: &[u8]) -> BTreeSet<EffectVoiceId> {
    aliases.iter().copied().map(effect_voice).collect()
}
fn event(fixture: &EventFixture) -> MusicEvent {
    match fixture {
        EventFixture::Timing {
            duration,
            articulation,
        } => MusicEvent::Timing {
            duration: MusicTurns(nz(*duration)),
            articulation: articulation.as_ref().map(|choice| Articulation {
                ratio: choice.ratio,
                strength: choice.strength,
            }),
        },
        EventFixture::Tone { pitch } => MusicEvent::Tone(mp(*pitch)),
        EventFixture::Sustain => MusicEvent::Sustain,
        EventFixture::Loudness { value } => MusicEvent::Loudness(*value),
        EventFixture::Ramp { turns, target } => MusicEvent::Ramp {
            turns: nz(*turns),
            target: *target,
        },
        EventFixture::MasterLoudness { value } => MusicEvent::MasterLoudness(*value),
        EventFixture::Timbre { identity } => MusicEvent::Timbre(TimbreId(*identity)),
        EventFixture::PitchOffset { fraction } => {
            assert_eq!(*fraction, 0);
            MusicEvent::Offset(PitchOffset::Zero)
        }
        EventFixture::Percussion { identity } => MusicEvent::Percussion(*identity),
        EventFixture::EchoMix {
            voices: selected,
            left,
            right,
        } => MusicEvent::EchoMix {
            voices: voices(selected),
            left: *left,
            right: *right,
        },
        EventFixture::EchoSpace {
            delay,
            feedback,
            filter,
        } => MusicEvent::EchoSpace {
            delay: *delay,
            feedback: *feedback,
            filter: *filter,
        },
        EventFixture::RepeatPhrase { phrase, count } => MusicEvent::Repeat {
            phrase: *phrase,
            count: nz(*count),
        },
        EventFixture::CompletePhrase => MusicEvent::Complete,
    }
}
fn song_mix(mix: &MixFixture) -> SongMix {
    SongMix {
        master: Loudness(mix.master_loudness),
        percussion: mix.percussion_set,
        echo_voices: mix.echo_voices.iter().map(|v| voice(*v)).collect(),
        echo_left: mix.echo_left,
        echo_right: mix.echo_right,
        echo_delay: mix.echo_delay,
        feedback: mix.feedback,
        filter: mix.filter_set,
        echo_enabled: mix.echo_writes_enabled,
    }
}
fn track(f: &TrackFixture, mix: &MixFixture, index: usize) -> (TrackState, TrackContent) {
    let position = match f.repeat {
        RepeatFixture::Inactive => {
            assert_eq!(f.position.phrase, 0);
            TrackPosition::Root {
                cursor: f.position.cursor,
            }
        }
        RepeatFixture::Active {
            count,
            return_cursor,
        } => TrackPosition::Repeated {
            phrase: f.position.phrase,
            cursor: f.position.cursor,
            remaining: nz(count),
            continuation: return_cursor,
        },
    };
    let ramp = match f.ramp {
        RampFixture::Inactive => None,
        RampFixture::Active {
            remaining,
            target,
            delta,
        } => Some(LoudnessRamp {
            remaining: nz(remaining),
            target,
            increment: delta,
        }),
    };
    assert_eq!(mix.tone_offsets[index], 0);
    let state = TrackState {
        position,
        note: MusicTurns(nz(f.note)),
        release: f.release,
        duration: MusicTurns(nz(f.duration)),
        articulation: f.articulation,
        pitch: mp(f.pitch),
        loudness: Loudness(f.loudness),
        ramp,
        timbre: TimbreId(mix.timbres[index]),
        offset: PitchOffset::Zero,
        strength: mix.note_strengths[index],
    };
    let graph = TrackContent {
        phrases: f
            .phrases
            .iter()
            .map(|p| p.iter().map(event).collect())
            .collect(),
    };
    (state, graph)
}
fn song(tracks: &[TrackFixture], mix: &MixFixture) -> (SongState, Vec<TrackContent>) {
    let (tracks, graphs) = tracks
        .iter()
        .enumerate()
        .map(|(index, fixture)| track(fixture, mix, index))
        .unzip();
    (
        SongState {
            tracks,
            mix: song_mix(mix),
        },
        graphs,
    )
}
fn silent_song(mix: &MixFixture) -> SongState {
    SongState {
        tracks: Vec::new(),
        mix: song_mix(mix),
    }
}
fn music_reply(identity: &str, original_byte: u8) -> ResidentMusicReply {
    ResidentMusicReply {
        identity: identity.into(),
        original_byte,
    }
}
fn idle_group(parts: usize) -> GroupState {
    GroupState {
        history: Vec::from_iter(std::iter::repeat_n(ReleaseMemory::Inactive, parts)),
        handled: Request::Absent,
        staged: Request::Absent,
        reply: Request::Absent,
        playback: Playback::Empty,
    }
}
fn fresh_state(song: SongState) -> State {
    State {
        sender: SenderCheckpoint::new(OfferCurrent::ENABLED),
        groups: enum_map::enum_map! {
            SoundGroup::Action => idle_group(1),
            SoundGroup::Ambient => idle_group(1),
            SoundGroup::Contact => idle_group(2),
        },
        song,
        music_reply: music_reply("invented earlier music reply", 0),
        resident_music_reply: music_reply("invented resident arrangement", 0),
        reservations: BTreeSet::new(),
    }
}
fn content(effects: BTreeMap<CueId, EffectClip>, tracks: Vec<TrackContent>) -> Content {
    Content {
        effect_bank: opening_bank(),
        effects,
        tracks,
    }
}
#[derive(serde::Serialize, Deserialize)]
struct Saved<T> {
    saved: T,
}
fn roundtrip<T: Clone + serde::Serialize + serde::de::DeserializeOwned>(state: &T) -> T {
    let saved = toml::to_string(&Saved {
        saved: state.clone(),
    })
    .expect("State serialization");
    toml::from_str::<Saved<T>>(&saved)
        .expect("State restoration")
        .saved
}
fn play(state: &mut State, content: &Content, work: &[EffectWork], cadence: FrameCadence) {
    let restored = roundtrip(state);
    assert_eq!(&restored, state, "restoring changes nothing");
    let admission = Admission {
        timbres: 2,
        echo_delay: 2,
    };
    let mut resumed = AudioPlayback::restore(content, admission, restored, None)
        .expect("admitted restored State");
    let mut live = AudioPlayback::restore(content, admission, state.clone(), None)
        .expect("admitted fixture State");
    live.play(work, cadence).expect("admitted frame");
    resumed
        .play(work, cadence)
        .expect("admitted restored frame");
    assert_eq!(
        resumed.state(),
        live.state(),
        "a restored State plays the same frame"
    );
    *state = live.into_state();
}
fn sender_progress(kind: ProgressKind, value: u8) -> SenderProgress {
    let turns = || nz(value);
    match kind {
        ProgressKind::Ready => SenderProgress::Ready,
        ProgressKind::AwaitCue => SenderProgress::AwaitCue(alias_cue(value)),
        ProgressKind::ClearDelay => SenderProgress::ClearDelay(turns()),
        ProgressKind::AwaitClear => SenderProgress::AwaitClear,
        ProgressKind::ResetDelay => SenderProgress::ResetDelay(turns()),
    }
}
fn sender_vector(row: &SenderRow) {
    let id = &row.id;
    let group = row.group.unwrap_or(SoundGroup::Action);
    let mut before = SenderCheckpoint::new(OfferCurrent::ENABLED);
    before.senders[group] = SenderState {
        queue: alias_queue(&row.queue),
        progress: sender_progress(row.state, row.value),
    };
    let carried_line = Request::Cue(match group {
        SoundGroup::Action => CueId::SamusSilence,
        SoundGroup::Ambient => CueId::BackgroundSilence,
        SoundGroup::Contact => CueId::Footstep,
    });
    before.request_lines[group] = carried_line;
    let restored = roundtrip(&before);
    assert_eq!(restored, before, "{id}");
    let bank = opening_bank();
    let mut live = EffectSender::restore(&bank, before).unwrap();
    let mut resumed = EffectSender::restore(&bank, restored).unwrap();
    let work = [SenderWork::Service {
        group,
        reply: alias_request(row.reply),
    }];
    live.apply(&work).unwrap();
    resumed.apply(&work).unwrap();
    assert_eq!(resumed.state(), live.state(), "{id}");
    let sender = &live.state().senders[group];
    assert_eq!(
        sender.progress,
        sender_progress(row.after_state, row.after_value),
        "{id}"
    );
    assert_eq!(sender.queue, alias_queue(&row.after_queue), "{id}");
    let presented = if row.present == -1 {
        carried_line
    } else {
        alias_request(u8::try_from(row.present).expect("presented cue alias"))
    };
    assert_eq!(live.state().request_lines[group], presented, "{id}");
}
fn offer_vector(row: &OfferRow) {
    let id = &row.id;
    let cue = alias_cue(row.cue);
    let group = row.group.unwrap_or(SoundGroup::Action);
    let mut rows = opening_rows();
    let bank_row = rows
        .iter_mut()
        .find(|bank_row| bank_row.cue == cue && bank_row.occasion == EffectOccasion::Usual)
        .unwrap();
    assert_eq!(bank_row.queue, Some(group), "{id}: offered cue group");
    bank_row.allowance = row.allowance;
    let bank = EffectBank::new(rows).unwrap();
    let mut before = SenderCheckpoint::new(OfferCurrent {
        sounds: row.sounds,
        demo: row.demo,
        power_bomb: row.power_bomb,
    });
    before.senders[group].queue = alias_queue(&row.queue);
    let mut sender = EffectSender::restore(&bank, before).unwrap();
    sender.offer(EffectOffer::usual(cue)).unwrap();
    assert_eq!(
        sender.state().senders[group].queue,
        alias_queue(&row.after_queue),
        "{id}"
    );
}
struct MusicTurn {
    before: SongState,
    graphs: Vec<TrackContent>,
    state: State,
}
fn music_turn(tracks: &[TrackFixture], mix: &MixFixture, reserved: Option<&[u8]>) -> MusicTurn {
    let (before, graphs) = song(tracks, mix);
    let mut state = fresh_state(before.clone());
    if let Some(reserved) = reserved {
        state.reservations = effect_voices(reserved);
    }
    play(
        &mut state,
        &content(BTreeMap::new(), graphs.clone()),
        &[],
        ONE_MUSIC_TURN,
    );
    assert_eq!(state.music_reply, state.resident_music_reply);
    MusicTurn {
        before,
        graphs,
        state,
    }
}
fn ramp_turns(track: &TrackState) -> u8 {
    let Some(ramp) = &track.ramp else {
        return 0;
    };
    ramp.remaining.get()
}
const fn repeats(track: &TrackState) -> u8 {
    match track.position {
        TrackPosition::Root { .. } => 0,
        TrackPosition::Repeated { remaining, .. } => remaining.get(),
    }
}
fn progress_vector(row: &ProgressRow, fixture_mix: &MixFixture) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    let before = &turn.before.tracks[0];
    assert_eq!(before.note.0.get(), row.note, "{id} note");
    assert_eq!(before.release, row.gate, "{id} gate");
    assert_eq!(before.duration.0.get(), row.duration, "{id} duration");
    assert_eq!(before.articulation, row.ratio, "{id} ratio");
    check_choices(
        id,
        &turn.graphs[0],
        &Choices {
            duration: Some(row.duration),
            ratio: Some(row.ratio),
            ..Choices::default()
        },
    );
    let track = &turn.state.song.tracks[0];
    assert_eq!(track.note.0.get(), row.after_note, "{id}");
    assert_eq!(track.release, row.after_gate, "{id}");
}
fn phrase_vector(row: &PhraseRow, fixture_mix: &MixFixture) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    assert_eq!(
        repeats(&turn.before.tracks[0]),
        row.remaining,
        "{id} remaining"
    );
    let track = &turn.state.song.tracks[0];
    let (phrase, cursor) = match track.position {
        TrackPosition::Root { cursor } => (0, cursor),
        TrackPosition::Repeated { phrase, cursor, .. } => (phrase, cursor),
    };
    assert_eq!(phrase, row.after_phrase, "{id}");
    assert_eq!(cursor, row.after_cursor, "{id}");
    assert_eq!(repeats(track), row.after_remaining, "{id}");
    let position = if repeats(track) == 0 {
        PhrasePosition::RootReturn
    } else {
        PhrasePosition::RepeatStart
    };
    assert_eq!(row.after_position, position, "{id}");
    assert_eq!(track.note.0.get(), row.after_note, "{id}");
    assert_eq!(track.release, row.after_release, "{id}");
    assert_eq!(track.pitch.get(), row.after_pitch, "{id}");
}
fn ramp_vector(row: &RampRow, fixture_mix: &MixFixture) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    let before = &turn.before.tracks[0];
    assert_eq!(before.loudness.0, row.volume, "{id} volume");
    check_choices(
        id,
        &turn.graphs[0],
        &Choices {
            target: Some(row.target),
            length: Some(row.length),
            ..Choices::default()
        },
    );
    let track = &turn.state.song.tracks[0];
    let ramp = ramp_from(before.loudness, nz(row.length), row.target);
    assert_eq!(ramp.increment, row.delta, "{id}");
    assert_eq!(track.loudness.0, row.after_volume, "{id}");
    assert_eq!(ramp_turns(track), row.after_remaining, "{id}");
    if let Some(active) = &track.ramp {
        assert_eq!(active.increment, ramp.increment, "{id}");
    }
}
fn restart_vector(row: &RestartRow, fixture_mix: &MixFixture) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    let (first, second) = (&turn.before.tracks[0], &turn.before.tracks[1]);
    assert_eq!(row.root_completed, 0, "{id}");
    assert_eq!(second.note.0.get(), row.other_note_remaining, "{id}");
    assert_eq!(repeats(second), row.other_repeat_remaining, "{id}");
    assert_eq!(ramp_turns(second), row.other_ramp_remaining, "{id}");
    assert_eq!(turn.before.mix.master.0, row.master_loudness, "{id}");
    assert_eq!(first.loudness.0, row.first_volume, "{id}");
    assert_eq!(second.loudness.0, row.second_volume, "{id}");
    let (duration, ramp_length, ramp_target) = intro_choices(&turn.graphs[0]);
    assert_eq!(duration, row.intro_first_duration, "{id}");
    assert_eq!(ramp_length, row.intro_first_ramp_length, "{id}");
    assert_eq!(ramp_target, row.intro_first_ramp_target, "{id}");
    assert_eq!(
        intro_choices(&turn.graphs[1]).0,
        row.intro_second_duration,
        "{id}"
    );
    let song = &turn.state.song;
    let (first, second) = (&song.tracks[0], &song.tracks[1]);
    assert_eq!(first.note.0.get(), row.after_first_note, "{id}");
    assert_eq!(second.note.0.get(), row.after_second_note, "{id}");
    assert_eq!(first.loudness.0, row.after_first_volume, "{id}");
    assert_eq!(second.loudness.0, row.after_second_volume, "{id}");
    assert_eq!(ramp_turns(first), row.after_first_ramp_remaining, "{id}");
    assert_eq!(ramp_turns(second), row.after_other_ramp_remaining, "{id}");
    assert_eq!(repeats(second), row.after_other_repeat_remaining, "{id}");
    assert!(
        matches!(second.position, TrackPosition::Root { .. }),
        "{id}"
    );
    assert_eq!(song.mix.master.0, row.after_master_loudness, "{id}");
}
fn control_vector(row: &ControlRow, fixture_mix: &MixFixture) {
    let id = &row.id;
    if matches!(row.filter, Some(filter) if filter != 0) {
        let (before, graphs) = song(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix));
        let content = content(BTreeMap::new(), graphs);
        let admission = Admission {
            timbres: 2,
            echo_delay: 2,
        };
        assert_eq!(
            AudioPlayback::restore(&content, admission, fresh_state(before), None).unwrap_err(),
            Inadmissible::SongGraph,
            "{id}"
        );
        return;
    }
    let turn = music_turn(
        &row.tracks,
        row.mix.as_ref().unwrap_or(fixture_mix),
        row.reserved_voices.as_deref(),
    );
    let before = &turn.before.tracks[0];
    if let Some(remaining) = row.ramp_remaining {
        assert_eq!(ramp_turns(before), remaining, "{id} ramp_remaining");
    }
    if let Some(ramp) = &before.ramp {
        assert_eq!(Some(ramp.target), row.ramp_target, "{id} ramp_target");
        assert_eq!(Some(ramp.increment), row.ramp_delta, "{id} ramp_delta");
    }
    check_choices(
        id,
        &turn.graphs[0],
        &Choices {
            duration: row.duration,
            ratio: row.ratio,
            value: row.value,
            target: None,
            length: None,
            voices: row.voices.as_deref(),
            left: row.left,
            right: row.right,
            delay: row.delay,
            feedback: row.feedback,
            filter: row.filter,
        },
    );
    check_control(row, &turn.state.song);
    if let Some(reserved) = &row.after_reserved_voices {
        assert_eq!(turn.state.reservations, effect_voices(reserved), "{id}");
    }
}
fn intro_choices(graph: &TrackContent) -> (u8, u8, u8) {
    let mut result = (0, 0, 0);
    for event in &graph.phrases[0] {
        match event {
            MusicEvent::Timing { duration, .. } => result.0 = duration.0.get(),
            MusicEvent::Ramp { turns, target } => {
                result.1 = turns.get();
                result.2 = *target;
            }
            MusicEvent::Tone(_) | MusicEvent::Sustain => break,
            MusicEvent::Loudness(_)
            | MusicEvent::MasterLoudness(_)
            | MusicEvent::Timbre(_)
            | MusicEvent::Offset(_)
            | MusicEvent::Percussion(_)
            | MusicEvent::EchoMix { .. }
            | MusicEvent::EchoSpace { .. }
            | MusicEvent::Repeat { .. }
            | MusicEvent::Complete => {}
        }
    }
    result
}
fn check_control(row: &ControlRow, song: &SongState) {
    let id = &row.id;
    let track = &song.tracks[0];
    let after = row.after_value;
    match row.kind {
        ControlKind::MasterLoudness => assert_eq!(Some(song.mix.master.0), after, "{id}"),
        ControlKind::Timbre => assert_eq!(Some(track.timbre.0), after, "{id}"),
        ControlKind::PitchOffset => {
            assert_eq!(track.offset, PitchOffset::Zero, "{id}");
            assert_eq!(after, Some(0), "{id}");
        }
        ControlKind::Articulation => {
            assert_eq!(Some(u16::from(track.strength)), after, "{id}");
            assert_eq!(Some(track.duration.0.get()), row.duration, "{id}");
            assert_eq!(Some(track.articulation), row.ratio, "{id}");
        }
        ControlKind::PercussionChoice => assert_eq!(Some(song.mix.percussion), after, "{id}"),
        ControlKind::EchoMix => {
            let selected = row.voices.as_deref().expect("echo-mix voices");
            assert_eq!(song.mix.echo_voices, voices(selected), "{id}");
            assert_eq!(Some(song.mix.echo_left), row.after_left, "{id}");
            assert_eq!(Some(song.mix.echo_right), row.after_right, "{id}");
            assert_eq!(Some(song.mix.echo_enabled), row.after_enabled, "{id}");
        }
        ControlKind::EchoSpace => {
            assert_eq!(Some(song.mix.echo_delay), row.after_delay, "{id}");
            assert_eq!(Some(song.mix.feedback), row.after_feedback, "{id}");
            assert_eq!(Some(song.mix.filter), row.after_filter, "{id}");
        }
        ControlKind::Loudness => {
            assert_eq!(Some(track.loudness.0), after, "{id}");
            assert_eq!(Some(ramp_turns(track)), row.after_ramp_remaining, "{id}");
        }
    }
}
#[derive(Default)]
struct Choices<'a> {
    duration: Option<u8>,
    ratio: Option<u8>,
    value: Option<u16>,
    target: Option<u8>,
    length: Option<u8>,
    voices: Option<&'a [u8]>,
    left: Option<u8>,
    right: Option<u8>,
    delay: Option<u8>,
    feedback: Option<u8>,
    filter: Option<u16>,
}
fn agree<T: Copy + PartialEq + std::fmt::Debug>(id: &str, key: &str, declared: Option<T>, made: T) {
    if let Some(declared) = declared {
        assert_eq!(declared, made, "{id} {key}");
    }
}
fn check_choices(id: &str, graph: &TrackContent, declared: &Choices<'_>) {
    for event in graph.phrases[0].iter().take_while(|e| {
        !matches!(
            e,
            MusicEvent::Tone(_)
                | MusicEvent::Sustain
                | MusicEvent::Repeat { .. }
                | MusicEvent::Complete
        )
    }) {
        check_choice(id, event, declared);
    }
}
fn check_choice(id: &str, event: &MusicEvent, declared: &Choices<'_>) {
    match event {
        MusicEvent::Timing {
            duration,
            articulation,
        } => {
            agree(id, "duration", declared.duration, duration.0.get());
            if let Some(choice) = articulation {
                agree(id, "ratio", declared.ratio, choice.ratio);
                agree(id, "value", declared.value, u16::from(choice.strength));
            }
        }
        MusicEvent::Ramp { turns, target } => {
            agree(id, "target", declared.target, *target);
            agree(id, "length", declared.length, turns.get());
        }
        MusicEvent::Loudness(v) | MusicEvent::MasterLoudness(v) => {
            agree(id, "value", declared.value, u16::from(*v));
        }
        MusicEvent::Timbre(v) => agree(id, "value", declared.value, v.0),
        MusicEvent::Offset(_) => agree(id, "value", declared.value, 0),
        MusicEvent::Percussion(v) => agree(id, "value", declared.value, *v),
        MusicEvent::EchoMix {
            voices: selected,
            left,
            right,
        } => {
            let declared_voices = declared.voices.expect("echo-mix voices");
            assert_eq!(*selected, voices(declared_voices), "{id} voices");
            agree(id, "left", declared.left, *left);
            agree(id, "right", declared.right, *right);
        }
        MusicEvent::EchoSpace {
            delay,
            feedback,
            filter,
        } => {
            agree(id, "delay", declared.delay, *delay);
            agree(id, "feedback", declared.feedback, *feedback);
            agree(id, "filter", declared.filter, *filter);
        }
        MusicEvent::Tone(_)
        | MusicEvent::Sustain
        | MusicEvent::Repeat { .. }
        | MusicEvent::Complete => {}
    }
}
fn inactive_vector(row: &InactiveRampRow, fixture_mix: &MixFixture) {
    assert_ne!(row.first_target, row.second_target);
    assert_ne!(row.first_delta, row.second_delta);
    let (song, graphs) = song(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix));
    assert!(song.tracks.iter().all(|t| t.ramp.is_none()));
    let content = content(BTreeMap::new(), graphs);
    let mut first = fresh_state(song.clone());
    let mut second = fresh_state(song);
    let mut last_ramp_turn = None;
    for turn in 0..row.music_turns {
        play(&mut first, &content, &[], ONE_MUSIC_TURN);
        play(&mut second, &content, &[], ONE_MUSIC_TURN);
        assert_eq!(first.song, second.song);
        if first.song.tracks.iter().any(|track| track.ramp.is_some()) {
            last_ramp_turn = Some(turn);
        }
    }
    assert!(
        last_ramp_turn.is_some(),
        "the songs start and finish ramps along the way"
    );
}
fn admission_vector(row: &AdmissionRow) {
    let root: Vec<_> = row.root.iter().map(event).collect();
    let first_boundary = root.iter().find(|event| {
        matches!(
            event,
            MusicEvent::Tone(_)
                | MusicEvent::Sustain
                | MusicEvent::Repeat { .. }
                | MusicEvent::Complete
        )
    });
    let admitted = matches!(
        first_boundary,
        Some(MusicEvent::Tone(_) | MusicEvent::Sustain)
    );
    let admission = if admitted {
        AdmissionExpected::Admitted
    } else {
        AdmissionExpected::Refused
    };
    assert_eq!(admission, row.admission, "{}", row.id);
}
fn each<'a, R>(
    seen: &mut BTreeSet<&'a str>,
    rows: &'a [R],
    id: fn(&R) -> &str,
    check: impl Fn(&R),
) {
    for row in rows {
        assert!(seen.insert(id(row)), "duplicate vector id");
        check(row);
    }
}
#[test]
fn every_vector_runs_through_the_model() {
    let root = vectors();
    assert_eq!(root.schema, "audio-transport-frames-v1");
    let mix = &root.fixture_mix;
    let mut seen = BTreeSet::new();
    each(&mut seen, &root.sender, |r| &r.id, sender_vector);
    each(&mut seen, &root.offer, |r| &r.id, offer_vector);
    each(
        &mut seen,
        &root.phrase,
        |r| &r.id,
        |r| phrase_vector(r, mix),
    );
    each(&mut seen, &root.ramp, |r| &r.id, |r| ramp_vector(r, mix));
    each(
        &mut seen,
        &root.restart,
        |r| &r.id,
        |r| restart_vector(r, mix),
    );
    each(
        &mut seen,
        &root.progress,
        |r| &r.id,
        |r| progress_vector(r, mix),
    );
    each(
        &mut seen,
        &root.staged,
        |r| &r.id,
        |r| support::staged_vector(r, mix),
    );
    each(
        &mut seen,
        &root.control,
        |r| &r.id,
        |r| control_vector(r, mix),
    );
    each(
        &mut seen,
        &root.effect,
        |r| &r.id,
        |r| support::effect_vector(r, mix),
    );
    each(
        &mut seen,
        &root.inactive_ramp,
        |r| &r.id,
        |r| inactive_vector(r, mix),
    );
    each(
        &mut seen,
        &root.content_admission,
        |r| &r.id,
        admission_vector,
    );
    each(
        &mut seen,
        &root.resident_reply,
        |r| &r.id,
        |r| support::resident_vector(r, mix),
    );
    each(
        &mut seen,
        &root.effect_history,
        |r| &r.id,
        |r| support::history_vector(r, &root),
    );
    each(
        &mut seen,
        &root.effect_echo,
        |r| &r.id,
        |r| support::echo_vector(r, &root),
    );
    each(
        &mut seen,
        &root.frame,
        |r| &r.id,
        |r| support::frame_vector(r, mix),
    );
    assert_eq!(seen.len(), 82);
}
