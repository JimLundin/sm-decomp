#![cfg(test)]

mod offer_bank;
mod support;
use offer_bank::{opening_bank, opening_rows};
use serde::Deserialize;
use sound::frame::{AudioPlayback, EffectCadence, FrameCadence, TurnCount};
use sound::{
    Admission, Articulation, Content, CueAllowance, CueId, CueQueue, DemoPlayback, EchoWrites,
    EffectBank, EffectBankRow, EffectClip, EffectOccasion, EffectOffer, EffectPartContent,
    EffectPitch, EffectSender, EffectSpan, EffectTurns, EffectVoiceId, EffectWork,
    ExplosionSuppression, GroupState, Inadmissible, LivePart, MusicEvent, MusicTurns, MusicalPitch,
    OfferCurrent, PartState, PitchMotion, PitchOffset, Playback, ReleaseHistory, ReleaseMemory,
    Request, ResidentMusicReply, SenderCheckpoint, SenderProgress, SenderState, SenderWork,
    SongMix, SongState, SoundGroup, Sounds, State, TimbreId, TrackContent, TrackPosition,
    TrackState, VoiceId, ramp_from,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;
use support::records::{
    AdmissionExpected, AdmissionRow, ControlKind, ControlRow, Decision, EchoRow, EffectRow,
    FirstPart, FrameCut, FrameRow, HistoryAction, HistoryRow, InactiveRampRow, OfferRow,
    PhrasePosition, PhraseRow, ProgressRow, RampRow, ResidentRow, RestartRow, SenderRow,
    StagedProtection, StagedRow, TrackFixture, Vectors, vectors,
};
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
struct SongFixture {
    state: SongState,
    graphs: Vec<TrackContent>,
}
fn song(tracks: &[TrackFixture], mix: &SongMix) -> SongFixture {
    SongFixture {
        state: SongState {
            tracks: tracks.iter().map(|fixture| fixture.state.clone()).collect(),
            mix: mix.clone(),
        },
        graphs: tracks
            .iter()
            .map(|fixture| fixture.content.clone())
            .collect(),
    }
}
fn silent_song(mix: &SongMix) -> SongState {
    SongState {
        tracks: Vec::new(),
        mix: mix.clone(),
    }
}
fn music_reply(identity: &str, original_byte: u8) -> ResidentMusicReply {
    ResidentMusicReply {
        identity: identity.into(),
        original_byte,
    }
}
fn idle_group(group: SoundGroup) -> GroupState {
    let parts = match group {
        SoundGroup::Contact => 2,
        SoundGroup::Action | SoundGroup::Ambient => 1,
    };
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
        groups: enum_map::EnumMap::from_fn(idle_group),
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
fn single_effect(cue: CueId, clip: EffectClip, tracks: Vec<TrackContent>) -> Content {
    content(BTreeMap::from([(cue, clip)]), tracks)
}
#[derive(serde::Serialize, Deserialize)]
struct Saved<T> {
    saved: T,
}
fn roundtrip<T: serde::Serialize + serde::de::DeserializeOwned>(state: &T) -> T {
    let saved = toml::to_string(&Saved { saved: state }).expect("State serialization");
    toml::from_str::<Saved<T>>(&saved)
        .expect("State restoration")
        .saved
}
fn after_turn(
    state: &State,
    content: &Content,
    work: &[EffectWork],
    cadence: FrameCadence,
) -> State {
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
    let _ = live.play(work, cadence).expect("admitted frame");
    let _ = resumed
        .play(work, cadence)
        .expect("admitted restored frame");
    assert_eq!(
        resumed.state(),
        live.state(),
        "a restored State plays the same frame"
    );
    live.into_state()
}
impl SenderRow {
    fn start_sender(
        &self,
        selected: SoundGroup,
        lane: SoundGroup,
        saved: SenderState,
    ) -> SenderState {
        if lane == selected {
            SenderState {
                queue: self.queue.clone(),
                progress: self.progress.clone(),
            }
        } else {
            saved
        }
    }
}

fn sender_vector(row: &SenderRow) {
    let id = &row.id;
    let group = row.group.unwrap_or(SoundGroup::Action);
    let baseline = SenderCheckpoint::new(OfferCurrent::ENABLED);
    let senders = baseline
        .senders
        .map(|lane, saved| row.start_sender(group, lane, saved));
    let carried_line = Request::Cue(match group {
        SoundGroup::Action => CueId::SamusSilence,
        SoundGroup::Ambient => CueId::BackgroundSilence,
        SoundGroup::Contact => CueId::Footstep,
    });
    let before = SenderCheckpoint {
        senders,
        request_lines: baseline
            .request_lines
            .map(|lane, line| if lane == group { carried_line } else { line }),
        current: baseline.current,
    };
    let restored = roundtrip(&before);
    assert_eq!(restored, before, "{id}");
    let bank = opening_bank();
    let mut live = EffectSender::restore(&bank, before).unwrap();
    let mut resumed = EffectSender::restore(&bank, restored).unwrap();
    let work = [SenderWork::Service {
        group,
        reply: row.reply,
    }];
    let _ = live.apply(&work).unwrap();
    let _ = resumed.apply(&work).unwrap();
    assert_eq!(resumed.state(), live.state(), "{id}");
    let sender = &live.state().senders[group];
    assert_eq!(sender.progress, row.after_progress, "{id}");
    assert_eq!(sender.queue, row.after_queue, "{id}");
    let presented = row.present.unwrap_or(carried_line);
    assert_eq!(live.state().request_lines[group], presented, "{id}");
}
impl OfferRow {
    fn start_sender(
        &self,
        selected: SoundGroup,
        lane: SoundGroup,
        saved: SenderState,
    ) -> SenderState {
        if lane == selected {
            SenderState {
                queue: self.queue.clone(),
                ..saved
            }
        } else {
            saved
        }
    }
}

fn offer_vector(row: &OfferRow) {
    let id = &row.id;
    let cue = row.cue;
    let group = row.group.unwrap_or(SoundGroup::Action);
    let rows = opening_rows();
    let bank_row = rows
        .iter()
        .find(|&&bank_row| is_usual_offer(bank_row, cue))
        .unwrap();
    assert_eq!(bank_row.queue, Some(group), "{id}: offered cue group");
    let allowance = row.allowance.cues();
    let allowed = rows.iter().map(|&entry| allowed_row(entry, cue, allowance));
    let bank = EffectBank::new(&Vec::from_iter(allowed)).unwrap();
    let baseline = SenderCheckpoint::new(OfferCurrent {
        sounds: row.sounds,
        demo: row.demo,
        power_bomb: row.power_bomb,
    });
    let before = SenderCheckpoint {
        senders: baseline
            .senders
            .map(|lane, saved| row.start_sender(group, lane, saved)),
        ..baseline
    };
    let mut sender = EffectSender::restore(&bank, before).unwrap();
    let _ = sender.offer(EffectOffer::usual(cue)).unwrap();
    assert_eq!(sender.state().senders[group].queue, row.after_queue, "{id}");
}
struct MusicTurn {
    before: SongState,
    content: Content,
    state: State,
}
fn music_turn(
    tracks: &[TrackFixture],
    mix: &SongMix,
    reserved: Option<&BTreeSet<EffectVoiceId>>,
) -> MusicTurn {
    let SongFixture {
        state: before,
        graphs,
    } = song(tracks, mix);
    let mut fresh = fresh_state(before.clone());
    if let Some(held) = reserved {
        fresh.reservations.clone_from(held);
    }
    let content = content(BTreeMap::new(), graphs);
    let state = after_turn(&fresh, &content, &[], ONE_MUSIC_TURN);
    assert_eq!(state.music_reply, state.resident_music_reply);
    MusicTurn {
        before,
        content,
        state,
    }
}
fn ramp_turns(track: &TrackState) -> u8 {
    let Some(ramp) = &track.ramp else {
        return 0;
    };
    ramp.remaining.get()
}
const fn root_cursor(position: &TrackPosition) -> Option<usize> {
    match position {
        &TrackPosition::Root { cursor } => Some(cursor),
        TrackPosition::Repeated { .. } => None,
    }
}
const fn repeats(track: &TrackState) -> u8 {
    match track.position {
        TrackPosition::Root { .. } => 0,
        TrackPosition::Repeated { remaining, .. } => remaining.get(),
    }
}
fn progress_vector(row: &ProgressRow, fixture_mix: &SongMix) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    let before = turn.before.tracks.first().expect("first saved track");
    assert_eq!(before.note.turns(), row.note, "{id} note");
    assert_eq!(before.release, row.gate, "{id} gate");
    assert_eq!(before.duration.turns(), row.duration, "{id} duration");
    assert_eq!(before.articulation, row.ratio, "{id} ratio");
    check_choices(
        id,
        turn.content.tracks.first().expect("first track graph"),
        &Choices {
            duration: Some(row.duration),
            ratio: Some(row.ratio),
            ..Choices::default()
        },
    );
    let track = turn.state.song.tracks.first().expect("first played track");
    assert_eq!(track.note.turns(), row.after_note, "{id}");
    assert_eq!(track.release, row.after_gate, "{id}");
}
struct PhraseCursor {
    phrase: usize,
    cursor: usize,
}
fn phrase_vector(row: &PhraseRow, fixture_mix: &SongMix) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    assert_eq!(
        repeats(turn.before.tracks.first().expect("first saved track")),
        row.remaining,
        "{id} remaining"
    );
    let track = turn.state.song.tracks.first().expect("first played track");
    let PhraseCursor { phrase, cursor } = match track.position {
        TrackPosition::Root { cursor } => PhraseCursor { phrase: 0, cursor },
        TrackPosition::Repeated { phrase, cursor, .. } => PhraseCursor { phrase, cursor },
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
    assert_eq!(track.note.turns(), row.after_note, "{id}");
    assert_eq!(track.release, row.after_release, "{id}");
    assert_eq!(track.pitch.get(), row.after_pitch, "{id}");
}
fn ramp_vector(row: &RampRow, fixture_mix: &SongMix) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    let before = turn.before.tracks.first().expect("first saved track");
    assert_eq!(before.loudness.0, row.volume, "{id} volume");
    check_choices(
        id,
        turn.content.tracks.first().expect("first track graph"),
        &Choices {
            target: Some(row.target),
            length: Some(row.length),
            ..Choices::default()
        },
    );
    let track = turn.state.song.tracks.first().expect("first played track");
    let ramp = ramp_from(before.loudness, nz(row.length), row.target);
    assert_eq!(ramp.increment, row.delta, "{id}");
    assert_eq!(track.loudness.0, row.after_volume, "{id}");
    assert_eq!(ramp_turns(track), row.after_remaining, "{id}");
    if let Some(active) = &track.ramp {
        assert_eq!(active.increment, ramp.increment, "{id}");
    }
}
fn restart_vector(row: &RestartRow, fixture_mix: &SongMix) {
    let id = &row.id;
    let turn = music_turn(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix), None);
    assert_ne!(
        turn.before.tracks.first_chunk::<2>(),
        None,
        "{id}: expected two saved tracks"
    );
    let [first, second] = turn.before.tracks.first_chunk().expect("two saved tracks");
    assert_eq!(row.root_completed, 0, "{id}");
    assert_eq!(second.note.turns(), row.second.note_remaining, "{id}");
    assert_eq!(repeats(second), row.second.repeat_remaining, "{id}");
    assert_eq!(ramp_turns(second), row.second.ramp_remaining, "{id}");
    assert_eq!(turn.before.mix.master.0, row.master_loudness, "{id}");
    assert_eq!(first.loudness.0, row.first.volume, "{id}");
    assert_eq!(second.loudness.0, row.second.volume, "{id}");
    let [first_graph, second_graph] = turn.content.tracks.first_chunk().expect("two track graphs");
    let intro = intro_choices(first_graph);
    assert_eq!(intro.duration, row.first.intro.duration, "{id}");
    assert_eq!(intro.ramp_length, row.first.intro.ramp_length, "{id}");
    assert_eq!(intro.ramp_target, row.first.intro.ramp_target, "{id}");
    assert_eq!(
        intro_choices(second_graph).duration,
        row.second.intro_duration,
        "{id}"
    );
    check_restarted_song(row, &turn.state.song);
}
fn check_restarted_song(row: &RestartRow, song: &SongState) {
    let id = &row.id;
    assert_ne!(
        song.tracks.first_chunk::<2>(),
        None,
        "{id}: expected two played tracks"
    );
    let [first_track, second_track] = song.tracks.first_chunk().expect("two played tracks");
    assert_eq!(first_track.note.turns(), row.after.first.note, "{id}");
    assert_eq!(second_track.note.turns(), row.after.second.note, "{id}");
    assert_eq!(first_track.loudness.0, row.after.first.volume, "{id}");
    assert_eq!(second_track.loudness.0, row.after.second.volume, "{id}");
    assert_eq!(
        ramp_turns(first_track),
        row.after.first.ramp_remaining,
        "{id}"
    );
    assert_eq!(
        ramp_turns(second_track),
        row.after.second.ramp_remaining,
        "{id}"
    );
    assert_eq!(
        repeats(second_track),
        row.after.second.repeat_remaining,
        "{id}"
    );
    assert_ne!(root_cursor(&second_track.position), None, "{id}");
    assert_eq!(song.mix.master.0, row.after.master_loudness, "{id}");
}
fn control_vector(row: &ControlRow, fixture_mix: &SongMix) {
    if matches!(row.filter, Some(filter) if filter != 0) {
        refuse_filtered_control(row, fixture_mix);
    } else {
        play_control(row, fixture_mix);
    }
}
fn refuse_filtered_control(row: &ControlRow, fixture_mix: &SongMix) {
    let id = &row.id;
    let SongFixture {
        state: before,
        graphs,
    } = song(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix));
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
}
fn play_control(row: &ControlRow, fixture_mix: &SongMix) {
    let id = &row.id;
    let turn = music_turn(
        &row.tracks,
        row.mix.as_ref().unwrap_or(fixture_mix),
        row.reserved_voices.as_ref(),
    );
    let before = turn.before.tracks.first().expect("first saved track");
    if let Some(remaining) = row.ramp_remaining {
        assert_eq!(ramp_turns(before), remaining, "{id} ramp_remaining");
    }
    if let Some(ramp) = &before.ramp {
        assert_eq!(Some(ramp.target), row.ramp_target, "{id} ramp_target");
        assert_eq!(Some(ramp.increment), row.ramp_delta, "{id} ramp_delta");
    }
    check_choices(
        id,
        turn.content.tracks.first().expect("first track graph"),
        &Choices {
            duration: row.duration,
            ratio: row.ratio,
            value: row.value,
            target: None,
            length: None,
            voices: row.voices.clone(),
            left: row.left,
            right: row.right,
            delay: row.delay,
            feedback: row.feedback,
            filter: row.filter,
        },
    );
    check_control(row, &turn.state.song);
    if let Some(reserved) = &row.after_reserved_voices {
        assert_eq!(&turn.state.reservations, reserved, "{id}");
    }
}
#[derive(Default)]
struct IntroChoices {
    duration: u8,
    ramp_length: u8,
    ramp_target: u8,
}
enum IntroBoundary {
    Sound,
    ControlFlow,
}

fn intro_boundary(event: &MusicEvent) -> Option<IntroBoundary> {
    match event {
        MusicEvent::Tone(_) | MusicEvent::Sustain => Some(IntroBoundary::Sound),
        MusicEvent::Repeat { .. } | MusicEvent::Complete => Some(IntroBoundary::ControlFlow),
        MusicEvent::Timing { .. }
        | MusicEvent::Ramp { .. }
        | MusicEvent::Loudness(_)
        | MusicEvent::MasterLoudness(_)
        | MusicEvent::Timbre(_)
        | MusicEvent::Offset(_)
        | MusicEvent::Percussion(_)
        | MusicEvent::EchoMix { .. }
        | MusicEvent::EchoSpace { .. } => None,
    }
}

fn intro_choices(graph: &TrackContent) -> IntroChoices {
    graph
        .phrases
        .first()
        .expect("root phrase")
        .iter()
        .take_while(|event| !matches!(intro_boundary(event), Some(IntroBoundary::Sound)))
        .fold(IntroChoices::default(), |choices, event| match event {
            MusicEvent::Timing { duration, .. } => IntroChoices {
                duration: duration.turns(),
                ..choices
            },
            &MusicEvent::Ramp { turns, target } => IntroChoices {
                ramp_length: turns.get(),
                ramp_target: target,
                ..choices
            },
            MusicEvent::Tone(_)
            | MusicEvent::Sustain
            | MusicEvent::Loudness(_)
            | MusicEvent::MasterLoudness(_)
            | MusicEvent::Timbre(_)
            | MusicEvent::Offset(_)
            | MusicEvent::Percussion(_)
            | MusicEvent::EchoMix { .. }
            | MusicEvent::EchoSpace { .. }
            | MusicEvent::Repeat { .. }
            | MusicEvent::Complete => choices,
        })
}
fn check_control(row: &ControlRow, song: &SongState) {
    let id = &row.id;
    let track = song.tracks.first().expect("first played track");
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
            assert_eq!(Some(track.duration.turns()), row.duration, "{id}");
            assert_eq!(Some(track.articulation), row.ratio, "{id}");
        }
        ControlKind::PercussionChoice => assert_eq!(Some(song.mix.percussion), after, "{id}"),
        ControlKind::EchoMix => {
            let selected = row.voices.as_ref().expect("echo-mix voices");
            assert_eq!(&song.mix.echo_voices, selected, "{id}");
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
struct Choices {
    duration: Option<u8>,
    ratio: Option<u8>,
    value: Option<u16>,
    target: Option<u8>,
    length: Option<u8>,
    voices: Option<BTreeSet<VoiceId>>,
    left: Option<u8>,
    right: Option<u8>,
    delay: Option<u8>,
    feedback: Option<u8>,
    filter: Option<u16>,
}
fn agree<T: Copy + PartialEq + std::fmt::Debug>(id: &str, key: &str, declared: Option<T>, made: T) {
    if let Some(declared_value) = declared {
        assert_eq!(declared_value, made, "{id} {key}");
    }
}
fn check_choices(id: &str, graph: &TrackContent, declared: &Choices) {
    for event in graph
        .phrases
        .first()
        .expect("root phrase")
        .iter()
        .take_while(|event| intro_boundary(event).is_none())
    {
        check_choice(id, event, declared);
    }
}
fn check_choice(id: &str, event: &MusicEvent, declared: &Choices) {
    match event {
        MusicEvent::Timing {
            duration,
            articulation,
        } => check_timing(id, declared, duration.turns(), articulation.as_ref()),
        &MusicEvent::Ramp { turns, target } => {
            agree(id, "target", declared.target, target);
            agree(id, "length", declared.length, turns.get());
        }
        &MusicEvent::Loudness(v) | &MusicEvent::MasterLoudness(v) => {
            agree(id, "value", declared.value, u16::from(v));
        }
        &MusicEvent::Timbre(TimbreId(v)) | &MusicEvent::Percussion(v) => {
            agree(id, "value", declared.value, v);
        }
        MusicEvent::Offset(_) => agree(id, "value", declared.value, 0),
        MusicEvent::EchoMix {
            voices: selected,
            left,
            right,
        } => check_echo_mix(id, declared, selected, [*left, *right]),
        &MusicEvent::EchoSpace {
            delay,
            feedback,
            filter,
        } => {
            agree(id, "delay", declared.delay, delay);
            agree(id, "feedback", declared.feedback, feedback);
            agree(id, "filter", declared.filter, filter);
        }
        MusicEvent::Tone(_)
        | MusicEvent::Sustain
        | MusicEvent::Repeat { .. }
        | MusicEvent::Complete => {}
    }
}
fn check_timing(id: &str, declared: &Choices, duration: u8, articulation: Option<&Articulation>) {
    agree(id, "duration", declared.duration, duration);
    if let Some(choice) = articulation {
        agree(id, "ratio", declared.ratio, choice.ratio);
        agree(id, "value", declared.value, u16::from(choice.strength));
    }
}
fn check_echo_mix(
    id: &str,
    declared: &Choices,
    selected: &BTreeSet<VoiceId>,
    [left, right]: [u8; 2],
) {
    let declared_voices = declared.voices.as_ref().expect("echo-mix voices");
    assert_eq!(selected, declared_voices, "{id} voices");
    agree(id, "left", declared.left, left);
    agree(id, "right", declared.right, right);
}
fn inactive_vector(row: &InactiveRampRow, fixture_mix: &SongMix) {
    assert_ne!(row.first_target, row.second_target);
    assert_ne!(row.first_delta, row.second_delta);
    let SongFixture {
        state: song,
        graphs,
    } = song(&row.tracks, row.mix.as_ref().unwrap_or(fixture_mix));
    assert_eq!(
        song.tracks.iter().find_map(|t| t.ramp.as_ref()),
        None,
        "no saved track starts in a ramp"
    );
    let content = content(BTreeMap::new(), graphs);
    let mut twins = TwinSongs {
        first: fresh_state(song.clone()),
        second: fresh_state(song),
    };
    let last_ramp_turn =
        (0..row.music_turns).fold(None, |last, turn| twins.played(&content, last, turn));
    assert_ne!(
        last_ramp_turn, None,
        "the songs start and finish ramps along the way"
    );
}
struct TwinSongs {
    first: State,
    second: State,
}
impl TwinSongs {
    fn played(&mut self, content: &Content, last: Option<u16>, turn: u16) -> Option<u16> {
        self.turn(content);
        if self.has_ramp() { Some(turn) } else { last }
    }
    fn turn(&mut self, content: &Content) {
        self.first = after_turn(&self.first, content, &[], ONE_MUSIC_TURN);
        self.second = after_turn(&self.second, content, &[], ONE_MUSIC_TURN);
        assert_eq!(self.first.song, self.second.song);
    }
    fn has_ramp(&self) -> bool {
        self.first
            .song
            .tracks
            .iter()
            .any(|track| track.ramp.is_some())
    }
}
fn allowed_row(bank_row: EffectBankRow, cue: CueId, allowance: u8) -> EffectBankRow {
    if is_usual_offer(bank_row, cue) {
        EffectBankRow {
            allowance,
            ..bank_row
        }
    } else {
        bank_row
    }
}
fn is_usual_offer(bank_row: EffectBankRow, cue: CueId) -> bool {
    bank_row.cue == cue && bank_row.occasion == EffectOccasion::Usual
}
fn admission_vector(row: &AdmissionRow) {
    let repeats = row
        .root
        .iter()
        .any(|event| matches!(event, MusicEvent::Repeat { .. }));
    assert_eq!(
        repeats,
        !row.repeated.is_empty(),
        "{} repeated phrase",
        row.id
    );
    let first_boundary = row.root.iter().find_map(intro_boundary);
    let admission = match first_boundary {
        Some(IntroBoundary::Sound) => AdmissionExpected::Admitted,
        Some(IntroBoundary::ControlFlow) | None => AdmissionExpected::Refused,
    };
    assert_eq!(admission, row.admission, "{}", row.id);
}
fn vector_ids(root: &Vectors) -> Vec<&str> {
    root.sender
        .iter()
        .map(|row| row.id.as_str())
        .chain(root.offer.iter().map(|row| row.id.as_str()))
        .chain(root.phrase.iter().map(|row| row.id.as_str()))
        .chain(root.ramp.iter().map(|row| row.id.as_str()))
        .chain(root.restart.iter().map(|row| row.id.as_str()))
        .chain(root.progress.iter().map(|row| row.id.as_str()))
        .chain(root.staged.iter().map(|row| row.id.as_str()))
        .chain(root.control.iter().map(|row| row.id.as_str()))
        .chain(root.effect.iter().map(|row| row.id.as_str()))
        .chain(root.inactive_ramp.iter().map(|row| row.id.as_str()))
        .chain(root.content_admission.iter().map(|row| row.id.as_str()))
        .chain(root.resident_reply.iter().map(|row| row.id.as_str()))
        .chain(root.effect_history.iter().map(|row| row.id.as_str()))
        .chain(root.effect_echo.iter().map(|row| row.id.as_str()))
        .chain(root.frame.iter().map(|row| row.id.as_str()))
        .collect()
}
#[test]
fn every_vector_runs_through_the_model() {
    let root = vectors();
    assert_eq!(root.schema, "audio-transport-frames-v2");
    let ids = vector_ids(&root);
    let seen = BTreeSet::from_iter(ids.iter().copied());
    assert_eq!(seen.len(), ids.len(), "duplicate vector id");
    run_music_vectors(&root);
    run_effect_vectors(&root);
    assert_eq!(seen.len(), 82);
}
fn run_music_vectors(root: &Vectors) {
    let mix = &root.fixture_mix;
    for row in &root.sender {
        sender_vector(row);
    }
    for row in &root.offer {
        offer_vector(row);
    }
    for row in &root.phrase {
        phrase_vector(row, mix);
    }
    for row in &root.ramp {
        ramp_vector(row, mix);
    }
    for row in &root.restart {
        restart_vector(row, mix);
    }
    for row in &root.progress {
        progress_vector(row, mix);
    }
    for row in &root.staged {
        support::staged_vector(row, mix);
    }
    for row in &root.control {
        control_vector(row, mix);
    }
}
fn run_effect_vectors(root: &Vectors) {
    let mix = &root.fixture_mix;
    for row in &root.effect {
        support::effect_vector(row, mix);
    }
    for row in &root.inactive_ramp {
        inactive_vector(row, mix);
    }
    for row in &root.content_admission {
        admission_vector(row);
    }
    for row in &root.resident_reply {
        support::resident_vector(row, mix);
    }
    for row in &root.effect_history {
        support::history_vector(row, root);
    }
    for row in &root.effect_echo {
        support::echo_vector(row, root);
    }
    for row in &root.frame {
        support::frame_vector(row, mix);
    }
}
