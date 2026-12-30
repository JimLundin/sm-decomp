#![cfg(test)]
mod offer_bank;

use offer_bank::{opening_bank, opening_rows};
use sound::frame::{AudioPlayback, EffectCadence, FrameCadence, TurnCount};
use sound::{
    Admission, Articulation, Content, CueAllowance, CueId, CueQueue, DemoPlayback, EchoWrites,
    EffectBank, EffectBankRow, EffectClip, EffectDisposition, EffectOccasion, EffectOffer,
    EffectOfferResult, EffectPartContent, EffectPitch, EffectSender, EffectSpan, EffectTurns,
    EffectVoiceId, EffectWork, ExplosionSuppression, GroupState, Inadmissible, LivePart, Loudness,
    MusicEvent, MusicTurns, MusicalPitch, OfferCurrent, OfferPermission, PartState, PitchMotion,
    PitchOffset, Playback, QueueError, ReleaseHistory, ReleaseMemory, Request, ResidentMusicReply,
    SenderCheckpoint, SenderProgress, SenderState, SenderWork, SongMix, SongState, SoundGroup,
    Sounds, SoundsWaiting, State, TimbreId, TrackContent, TrackPosition, TrackState,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::iter::repeat_n;
use std::num::NonZeroU8;

const EVERY_FRAME: FrameCadence = FrameCadence {
    effects: EffectCadence::AroundService {
        before: TurnCount::ZERO,
        after: TurnCount::ONE,
    },
    music: TurnCount::ONE,
};
const fn positive(value: u8) -> NonZeroU8 {
    NonZeroU8::new(value).expect("positive invented duration")
}
const fn mp(value: u8) -> MusicalPitch {
    MusicalPitch::new(value).expect("admitted musical pitch")
}
const fn ep(value: u8) -> EffectPitch {
    EffectPitch::new(value).expect("admitted effect pitch")
}
fn ordinary_effect(pitch: EffectPitch) -> EffectClip {
    EffectClip {
        parts: Vec::from([EffectPartContent {
            spans: Vec::from([EffectSpan {
                duration: EffectTurns(positive(20)),
                pitch,
                timbre: TimbreId(0),
                motion: None,
            }]),
            loop_start: None,
        }]),
    }
}

const INVENTED_CUES: [CueId; 8] = [
    CueId::Footstep,
    CueId::PlainSpin,
    CueId::SpinEnded,
    CueId::Land,
    CueId::Beam,
    CueId::SamusSilence,
    CueId::BackgroundSilence,
    CueId::Door,
];

fn door_effect() -> EffectClip {
    EffectClip {
        parts: Vec::from_iter(std::iter::repeat_n(
            EffectPartContent {
                spans: Vec::from([EffectSpan {
                    duration: EffectTurns(positive(255)),
                    pitch: ep(13),
                    timbre: TimbreId(0),
                    motion: Some(PitchMotion {
                        speed: positive(200),
                        target: ep(14),
                    }),
                }]),
                loop_start: None,
            },
            2,
        )),
    }
}

fn invented_effects(spin_pitch: EffectPitch) -> BTreeMap<CueId, EffectClip> {
    let ordinary = ordinary_effect(ep(24));
    let clips = [
        ordinary.clone(),
        ordinary_effect(spin_pitch),
        ordinary.clone(),
        ordinary.clone(),
        ordinary.clone(),
        ordinary.clone(),
        ordinary,
        door_effect(),
    ];
    INVENTED_CUES.into_iter().zip(clips).collect()
}
enum RootNote {
    Tone(MusicalPitch),
    Sustain,
}

impl RootNote {
    const STANDARD: Self = Self::Tone(mp(24));

    const fn event(self) -> MusicEvent {
        match self {
            Self::Tone(pitch) => MusicEvent::Tone(pitch),
            Self::Sustain => MusicEvent::Sustain,
        }
    }
}

enum RootPhrase {
    Playing(RootNote),
    WithoutNote,
    WithoutEnd,
    MissingRepeatTarget,
}

impl RootPhrase {
    const STANDARD: Self = Self::Playing(RootNote::STANDARD);

    fn events(self) -> Vec<MusicEvent> {
        let timing = MusicEvent::Timing {
            duration: MusicTurns(positive(4)),
            articulation: Some(Articulation {
                ratio: 128,
                strength: 64,
            }),
        };
        let repeat = MusicEvent::Repeat {
            phrase: 1,
            count: positive(2),
        };
        match self {
            Self::Playing(note) => Vec::from([timing, note.event(), repeat, MusicEvent::Complete]),
            Self::WithoutNote => Vec::from([timing, repeat, MusicEvent::Complete]),
            Self::WithoutEnd => Vec::from([timing, RootNote::STANDARD.event(), repeat]),
            Self::MissingRepeatTarget => Vec::from([
                timing,
                RootNote::STANDARD.event(),
                MusicEvent::Repeat {
                    phrase: 2,
                    count: positive(2),
                },
                MusicEvent::Complete,
            ]),
        }
    }
}

enum RepeatedPhrase {
    Standard,
    WithoutSustain,
    WithPrelude(MusicEvent),
    ReplacingRamp(MusicEvent),
}

impl RepeatedPhrase {
    fn events(self) -> Vec<MusicEvent> {
        let ramp = MusicEvent::Ramp {
            turns: positive(3),
            target: 10,
        };
        let sustain = MusicEvent::Sustain;
        match self {
            Self::Standard => Vec::from([ramp, sustain, MusicEvent::Complete]),
            Self::WithoutSustain => Vec::from([ramp, MusicEvent::Complete]),
            Self::WithPrelude(before) => Vec::from([before, ramp, sustain, MusicEvent::Complete]),
            Self::ReplacingRamp(event) => Vec::from([event, sustain, MusicEvent::Complete]),
        }
    }
}

enum PrimaryGraph {
    Empty,
    Root(RootPhrase),
    Repeat(RepeatedPhrase),
}

impl PrimaryGraph {
    fn track(self) -> TrackContent {
        let phrases = match self {
            Self::Empty => Vec::new(),
            Self::Root(root) => Vec::from([root.events(), RepeatedPhrase::Standard.events()]),
            Self::Repeat(repeated) => Vec::from([RootPhrase::STANDARD.events(), repeated.events()]),
        };
        TrackContent { phrases }
    }
}

fn invented_content() -> Content {
    invented_content_with(PrimaryGraph::Root(RootPhrase::STANDARD), ep(24))
}

fn invented_content_with(primary: PrimaryGraph, spin_pitch: EffectPitch) -> Content {
    content_with_tracks(
        primary,
        PrimaryGraph::Root(RootPhrase::STANDARD),
        spin_pitch,
    )
}

fn content_with_tracks(
    primary: PrimaryGraph,
    secondary: PrimaryGraph,
    spin_pitch: EffectPitch,
) -> Content {
    let effects = invented_effects(spin_pitch);
    let track = secondary.track();
    let opening = opening_rows();
    assert_ne!(
        opening.iter().copied().position(is_plain_spin),
        None,
        "plain spin is admitted"
    );
    let rows = Vec::from_iter(opening.into_iter().map(with_spin_allowance));
    let effect_bank = EffectBank::new(&rows).expect("admitted invented content");
    let first = primary.track();
    Content {
        effect_bank,
        effects,
        tracks: Vec::from([first, track]),
    }
}
const fn invented_track(pitch: MusicalPitch) -> TrackState {
    TrackState {
        position: TrackPosition::Root { cursor: 0 },
        note: MusicTurns(positive(1)),
        release: 0,
        duration: MusicTurns(positive(4)),
        articulation: 128,
        pitch,
        loudness: Loudness(2560),
        ramp: None,
        timbre: TimbreId(0),
        offset: PitchOffset::Zero,
        strength: 64,
    }
}

fn invented_song(first_pitch: MusicalPitch) -> SongState {
    let first = invented_track(first_pitch);
    let second = invented_track(mp(24));
    SongState {
        tracks: Vec::from([first, second]),
        mix: SongMix {
            master: Loudness(25600),
            percussion: 0,
            echo_voices: BTreeSet::new(),
            echo_left: 0,
            echo_right: 0,
            echo_delay: 2,
            feedback: 0,
            filter: 0,
            echo_enabled: EchoWrites::Disabled,
        },
    }
}
const fn quiet_group(history: ReleaseHistory) -> GroupState {
    GroupState {
        history,
        handled: Request::Absent,
        staged: Request::Absent,
        reply: Request::Absent,
        playback: Playback::Empty,
    }
}
#[derive(Clone, Copy)]
enum ContactCheckpoint {
    Quiet,
    Prepared { cue: CueId, staged: Request },
}

impl ContactCheckpoint {
    fn group(self) -> GroupState {
        let history = Vec::from([ReleaseMemory::Inactive, ReleaseMemory::Active(positive(2))]);
        match self {
            Self::Quiet => quiet_group(history),
            Self::Prepared { cue, staged } => GroupState {
                playback: Playback::Prepared { cue },
                staged,
                ..quiet_group(history)
            },
        }
    }
}

enum ActionCheckpoint {
    Quiet,
    AwaitingSpin,
    Spinning(EffectPitch),
}

impl ActionCheckpoint {
    const fn request(&self) -> Request {
        match self {
            Self::Quiet => Request::Absent,
            Self::AwaitingSpin | Self::Spinning(_) => Request::Cue(CueId::PlainSpin),
        }
    }

    const fn sender_progress(&self) -> SenderProgress {
        match self {
            Self::AwaitingSpin => SenderProgress::AwaitCue(CueId::PlainSpin),
            Self::Quiet | Self::Spinning(_) => SenderProgress::Ready,
        }
    }

    fn group(&self) -> GroupState {
        let request = self.request();
        match self {
            Self::Quiet | Self::AwaitingSpin => quiet_group(Vec::from([ReleaseMemory::Inactive])),
            &Self::Spinning(pitch) => GroupState {
                history: Vec::from([ReleaseMemory::Active(positive(2))]),
                handled: request,
                staged: request,
                reply: Request::Absent,
                playback: Playback::Active {
                    cue: CueId::PlainSpin,
                    parts: Vec::from([PartState::Live(LivePart {
                        voice: EffectVoiceId::V7,
                        cursor: 1,
                        instruction: 0,
                        pitch,
                        fraction: 31,
                        motion: None,
                    })]),
                },
            },
        }
    }
}

fn new_audio() -> State {
    audio_with_contact(ContactCheckpoint::Quiet)
}

fn audio_with_contact(contact: ContactCheckpoint) -> State {
    invented_audio(&ActionCheckpoint::Quiet, contact)
}

fn is_plain_spin(row: EffectBankRow) -> bool {
    EffectOffer::new(row.cue, row.occasion)
        == EffectOffer::new(CueId::PlainSpin, EffectOccasion::Usual)
}

fn with_spin_allowance(row: EffectBankRow) -> EffectBankRow {
    if is_plain_spin(row) {
        EffectBankRow {
            allowance: 3,
            ..row
        }
    } else {
        row
    }
}

fn invented_audio(action: &ActionCheckpoint, contact: ContactCheckpoint) -> State {
    audio_with_pitch(action, contact, mp(24))
}

fn audio_with_pitch(
    action: &ActionCheckpoint,
    contact: ContactCheckpoint,
    first_pitch: MusicalPitch,
) -> State {
    let resident = ResidentMusicReply {
        identity: "ordinary caller arrangement".into(),
        original_byte: 42,
    };
    let sender = SenderCheckpoint::new(OfferCurrent::ENABLED);
    State {
        sender: SenderCheckpoint {
            request_lines: sender.request_lines.map(|group, line| match group {
                SoundGroup::Action => action.request(),
                SoundGroup::Ambient | SoundGroup::Contact => line,
            }),
            senders: sender.senders.map(|group, lane| match group {
                SoundGroup::Action => SenderState {
                    progress: action.sender_progress(),
                    ..lane
                },
                SoundGroup::Ambient | SoundGroup::Contact => lane,
            }),
            ..sender
        },
        groups: enum_map::EnumMap::from_array([
            action.group(),
            quiet_group(Vec::from([ReleaseMemory::Inactive])),
            contact.group(),
        ]),
        song: invented_song(first_pitch),
        music_reply: resident.clone(),
        resident_music_reply: resident,
        reservations: BTreeSet::new(),
    }
}
fn save<T: serde::Serialize>(saved: &T) -> String {
    toml::to_string(saved).expect("save the whole value")
}
fn restore<T: serde::de::DeserializeOwned>(saved: &str) -> T {
    toml::from_str(saved).expect("restore the whole value")
}
#[test]
fn complete_public_caller_example() {
    let content = invented_content();
    let spin = EffectWork::Offer(EffectOffer::usual(CueId::PlainSpin));
    let mut caller = AudioPlayback::restore(&content, INVENTED, new_audio(), None).unwrap();
    let _ = caller.play(&[spin], EVERY_FRAME).unwrap();
    let audio = caller.state();
    assert_eq!(
        audio.sender.request_lines[SoundGroup::Action],
        Request::Cue(CueId::PlainSpin)
    );
    assert_eq!(
        audio.sender.senders[SoundGroup::Action].progress,
        SenderProgress::AwaitCue(CueId::PlainSpin)
    );
    let restored: State = restore(&save(&audio));
    assert_eq!(restored, audio);
    let mut resumed = AudioPlayback::restore(&content, INVENTED, restored, None).unwrap();
    for _ in 0..6 {
        let _ = resumed.play(&[], EVERY_FRAME).unwrap();
        let _ = caller.play(&[], EVERY_FRAME).unwrap();
    }
    assert_eq!(resumed.state(), caller.state());
    check_resumed_caller(&resumed.state());
}

fn check_resumed_caller(resumed_state: &State) {
    assert_eq!(
        resumed_state.sender.senders[SoundGroup::Action].progress,
        SenderProgress::Ready
    );
    assert_eq!(
        resumed_state.groups[SoundGroup::Action].reply,
        Request::Absent
    );
    assert_eq!(
        resumed_state.groups[SoundGroup::Action]
            .playback
            .owned_voices(),
        BTreeSet::from([EffectVoiceId::V7])
    );
    assert_eq!(
        resumed_state.music_reply,
        resumed_state.resident_music_reply
    );
    assert_eq!(resumed_state.music_reply.original_byte, 42);
}
#[test]
fn a_frame_completes_at_most_two_turns_of_a_kind() {
    assert_eq!(TurnCount::new(0), Some(TurnCount::ZERO));
    assert_eq!(TurnCount::new(2), Some(TurnCount::TWO));
    assert_eq!(TurnCount::new(3), None);
}
#[test]
fn restore_refuses_an_overfull_queue() {
    let content = invented_content();
    let maximum = usize::from(CueAllowance::Fifteen.cues());
    let full = CueQueue::try_from(VecDeque::from(Vec::from_iter(std::iter::repeat_n(
        CueId::PlainSpin,
        maximum,
    ))))
    .expect("full queue");
    let audio = with_action_queue(new_audio(), &full);
    let restored: State = restore(&save(&audio));
    assert_eq!(restored, audio);
    assert_eq!(
        CueQueue::try_from(VecDeque::from_iter(repeat_n(CueId::PlainSpin, maximum + 1))),
        Err(QueueError::Overfull)
    );
    let offer = EffectWork::Offer(EffectOffer::usual(CueId::SpinEnded));
    let quiet = FrameCadence {
        effects: EffectCadence::WithoutService(TurnCount::ZERO),
        music: TurnCount::ZERO,
    };
    assert_eq!(played(audio, &content, &[offer], quiet), restored);
}

fn with_action_queue(audio: State, queue: &CueQueue) -> State {
    let sender = audio.sender;
    let senders = sender.senders.map(|group, lane| match group {
        SoundGroup::Action => SenderState {
            queue: queue.clone(),
            ..lane
        },
        SoundGroup::Ambient | SoundGroup::Contact => lane,
    });
    State {
        sender: SenderCheckpoint { senders, ..sender },
        ..audio
    }
}

fn restore_pitch<
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
>(
    original: &T,
) -> T {
    let saved = save(original);
    let restored: T = restore(&saved);
    assert_eq!(&restored, original);
    assert_eq!(save(&restored), saved);
    restored
}

#[test]
fn restore_musical_pitch_at_saved_boundaries() {
    assert_eq!(MusicalPitch::new(18), None);
    assert_eq!(MusicalPitch::new(52), None);
    let one_music_turn = FrameCadence {
        effects: EffectCadence::WithoutService(TurnCount::ZERO),
        music: TurnCount::ONE,
    };
    for pitch in [19, 51] {
        let sustaining = PrimaryGraph::Root(RootPhrase::Playing(RootNote::Sustain));
        let sounding = PrimaryGraph::Root(RootPhrase::Playing(RootNote::Tone(mp(pitch))));
        let content = content_with_tracks(sustaining, sounding, ep(24));
        let restored_content = restore_pitch(&content);
        let quiet = audio_with_pitch(
            &ActionCheckpoint::Quiet,
            ContactCheckpoint::Quiet,
            mp(pitch),
        );
        let audio = played(quiet, &restored_content, &[], one_music_turn);
        let [sustained, sounded] = audio.song.tracks.first_chunk().expect("two playing tracks");
        assert_eq!(sustained.pitch, mp(pitch));
        assert_eq!(sounded.pitch, mp(pitch));
        let restored = played(
            restore_pitch(&audio),
            &restored_content,
            &[],
            one_music_turn,
        );
        assert_eq!(
            restored,
            played(audio, &restored_content, &[], one_music_turn)
        );
    }
}
#[test]
fn restore_effect_pitch_at_saved_boundaries() {
    assert_eq!(EffectPitch::new(72), None);
    assert_eq!(ep(70).carry(1), ep(71));
    assert_eq!(ep(71).carry(u8::MAX), ep(71));
    let one_effect_turn = FrameCadence {
        effects: EffectCadence::WithoutService(TurnCount::ONE),
        music: TurnCount::ZERO,
    };
    for pitch in [0, 71] {
        let content = invented_content_with(PrimaryGraph::Root(RootPhrase::STANDARD), ep(pitch));
        let restored_content = restore_pitch(&content);
        let spinning = invented_audio(
            &ActionCheckpoint::Spinning(ep(pitch)),
            ContactCheckpoint::Quiet,
        );
        let audio = played(spinning, &restored_content, &[], one_effect_turn);
        let restored = played(
            restore_pitch(&audio),
            &restored_content,
            &[],
            one_effect_turn,
        );
        assert_eq!(
            restored,
            played(audio, &restored_content, &[], one_effect_turn)
        );
    }
}
fn played(state: State, content: &Content, work: &[EffectWork], cadence: FrameCadence) -> State {
    let mut playback =
        AudioPlayback::restore(content, INVENTED, state, None).expect("admitted playback");
    let _ = playback.play(work, cadence).expect("admitted frame");
    playback.into_state()
}
const INVENTED: Admission = Admission {
    timbres: 1,
    echo_delay: 2,
};
fn refusal(change: impl FnOnce(&mut State, &mut Content)) -> Result<(), Inadmissible> {
    let mut audio = new_audio();
    let mut content = invented_content();
    change(&mut audio, &mut content);
    INVENTED.state(&audio, &content, None)
}
const fn live(voice: EffectVoiceId, cursor: usize) -> PartState {
    PartState::Live(LivePart {
        voice,
        cursor,
        instruction: 1,
        pitch: ep(13),
        fraction: 0,
        motion: None,
    })
}
fn door_parts(audio: &mut State, parts: Vec<PartState>) {
    audio.groups[SoundGroup::Contact].replace_playback(Playback::Active {
        cue: CueId::Door,
        parts,
    });
}
#[test]
fn the_invented_content_and_state_are_admitted() {
    assert_eq!(INVENTED.content(&invented_content()), Ok(()));
    assert_eq!(refusal(|_, _| {}), Ok(()));
    assert_eq!(
        refusal(|audio, _| door_parts(
            audio,
            Vec::from([live(EffectVoiceId::V7, 1), PartState::Finished])
        )),
        Ok(())
    );
}
#[test]
fn admission_refuses_a_song_graph_outside_its_shape() {
    for (index, graph) in [
        PrimaryGraph::Empty,
        PrimaryGraph::Root(RootPhrase::WithoutNote),
        PrimaryGraph::Root(RootPhrase::WithoutEnd),
        PrimaryGraph::Repeat(RepeatedPhrase::WithoutSustain),
        PrimaryGraph::Root(RootPhrase::MissingRepeatTarget),
        PrimaryGraph::Repeat(RepeatedPhrase::WithPrelude(MusicEvent::Repeat {
            phrase: 1,
            count: positive(2),
        })),
        PrimaryGraph::Repeat(RepeatedPhrase::WithPrelude(MusicEvent::Timing {
            duration: MusicTurns(positive(4)),
            articulation: None,
        })),
        PrimaryGraph::Repeat(RepeatedPhrase::ReplacingRamp(MusicEvent::Timbre(TimbreId(
            1,
        )))),
        PrimaryGraph::Repeat(RepeatedPhrase::ReplacingRamp(MusicEvent::EchoMix {
            voices: BTreeSet::new(),
            left: 128,
            right: 0,
        })),
        PrimaryGraph::Repeat(RepeatedPhrase::ReplacingRamp(MusicEvent::EchoSpace {
            delay: 3,
            feedback: 0,
            filter: 0,
        })),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            INVENTED.state(&new_audio(), &invented_content_with(graph, ep(24)), None),
            Err(Inadmissible::SongGraph),
            "graph fixture {index}"
        );
    }
}

fn door_clip(content: &mut Content) -> &mut EffectClip {
    content
        .effects
        .get_mut(&CueId::Door)
        .expect("invented door clip")
}

fn door_part(content: &mut Content) -> &mut EffectPartContent {
    door_clip(content)
        .parts
        .first_mut()
        .expect("invented door part")
}

fn door_span(content: &mut Content) -> &mut EffectSpan {
    door_part(content)
        .spans
        .first_mut()
        .expect("invented door span")
}

fn first_saved_track(audio: &mut State) -> &mut TrackState {
    audio.song.tracks.first_mut().expect("invented first track")
}

#[test]
fn admission_refuses_effect_content_beyond_its_group_or_timbres() {
    let expected = Err(Inadmissible::EffectContent);
    assert_eq!(
        refusal(|_, content| door_clip(content).parts.clear()),
        expected
    );
    assert_eq!(
        refusal(|_, content| {
            let clip = door_clip(content);
            let duplicate = clip.parts.first().expect("invented door part").clone();
            clip.parts.push(duplicate);
        }),
        expected
    );
    assert_eq!(
        refusal(|_, content| door_part(content).spans.clear()),
        expected
    );
    assert_eq!(
        refusal(|_, content| door_part(content).loop_start = Some(1)),
        expected
    );
    assert_eq!(
        refusal(|_, content| door_span(content).timbre = TimbreId(1)),
        expected
    );
    assert_eq!(
        refusal(|_, content| door_span(content).pitch = ep(14)),
        expected
    );
    assert_eq!(
        refusal(|_, content| {
            let door = door_clip(content).clone();
            let _ = content.effects.insert(CueId::Beam, door);
        }),
        Err(Inadmissible::EffectContent)
    );
}
#[test]
fn playback_restore_pairs_every_saved_track_with_its_graph() {
    let content = invented_content();
    let state = new_audio();
    for kept in 0..=content.tracks.len() {
        let mut changed_content = content.clone();
        let mut next_state = state.clone();
        changed_content.tracks.truncate(kept);
        next_state.song.tracks.truncate(kept);
        let restored =
            AudioPlayback::restore(&changed_content, INVENTED, next_state.clone(), None).unwrap();
        assert_eq!(restored.into_state(), next_state);
    }

    let mut extra_state = state.clone();
    extra_state.song.tracks.push(
        state
            .song
            .tracks
            .first()
            .expect("invented first track")
            .clone(),
    );
    assert_eq!(
        AudioPlayback::restore(&content, INVENTED, extra_state, None).unwrap_err(),
        Inadmissible::SavedSong,
    );
    let mut extra_graph = content.clone();
    extra_graph.tracks.push(
        content
            .tracks
            .first()
            .expect("invented first graph")
            .clone(),
    );
    assert_eq!(
        AudioPlayback::restore(&extra_graph, INVENTED, state, None).unwrap_err(),
        Inadmissible::SavedSong,
    );
}

#[test]
fn admission_refuses_a_saved_song_off_its_graph_or_mix() {
    let expected = Err(Inadmissible::SavedSong);
    assert_eq!(refusal(|audio, _| audio.song.tracks.truncate(1)), expected);
    assert_eq!(refusal(|audio, _| audio.song.mix.echo_delay = 3), expected);
    assert_eq!(refusal(|audio, _| audio.song.mix.feedback = 128), expected);
    assert_eq!(refusal(|audio, _| audio.song.mix.filter = 1), expected);
    assert_eq!(
        refusal(|audio, _| audio.song.mix.echo_left = 127 * 256 + 1),
        expected
    );
    assert_eq!(
        refusal(|audio, _| audio.song.mix.echo_right = 127 * 256 + 1),
        expected
    );
    assert_eq!(
        refusal(|audio, _| first_saved_track(audio).timbre = TimbreId(1)),
        expected
    );
    assert_eq!(
        refusal(|audio, _| first_saved_track(audio).position = TrackPosition::Root { cursor: 4 }),
        expected
    );
    check_repeat_positions();
}

fn check_repeat_positions() {
    let repeated = |remaining, continuation| TrackPosition::Repeated {
        phrase: 1,
        cursor: 0,
        remaining: positive(remaining),
        continuation,
    };
    assert_eq!(
        refusal(|audio, _| {
            audio.song.mix.echo_left = 127 * 256;
            first_saved_track(audio).position = repeated(2, 3);
        }),
        Ok(())
    );
    for position in [repeated(3, 3), repeated(2, 2), repeated(2, 0)] {
        assert_eq!(
            refusal(|audio, _| first_saved_track(audio).position = position),
            Err(Inadmissible::SavedSong)
        );
    }
}
#[test]
fn admission_refuses_a_queued_or_awaited_cue_of_another_group() {
    assert_eq!(
        refusal(|audio, _| {
            audio.sender.senders[SoundGroup::Action].queue =
                VecDeque::from([CueId::Land]).try_into().unwrap();
        }),
        Err(Inadmissible::SenderGroup)
    );
    assert_eq!(
        refusal(|audio, _| {
            audio.sender.senders[SoundGroup::Action].progress =
                SenderProgress::AwaitCue(CueId::Land);
        }),
        Err(Inadmissible::SenderGroup)
    );
}
#[test]
fn admission_refuses_a_group_without_its_history_or_its_own_cues() {
    assert_eq!(
        refusal(|audio, _| audio.groups[SoundGroup::Contact].history.truncate(1)),
        Err(Inadmissible::EffectHistory)
    );
    assert_eq!(
        refusal(
            |audio, _| audio.sender.request_lines[SoundGroup::Action] = Request::Cue(CueId::Land)
        ),
        Err(Inadmissible::RequestFamily)
    );
    let shaft = Request::Cue(CueId::ShaftExplosion);
    assert_eq!(
        refusal(|audio, _| audio.groups[SoundGroup::Ambient].staged = shaft),
        Ok(())
    );
    assert_eq!(
        refusal(|audio, content| {
            let clip = content
                .effects
                .get(&CueId::Land)
                .expect("invented land clip")
                .clone();
            let _ = content.effects.insert(CueId::ShaftExplosion, clip);
            audio.groups[SoundGroup::Ambient].staged = shaft;
        }),
        Ok(())
    );
    assert_eq!(
        refusal(|audio, _| {
            audio.groups[SoundGroup::Action].playback = Playback::Prepared { cue: CueId::Door };
        }),
        Err(Inadmissible::PreparedCue)
    );
}
#[test]
fn admission_refuses_live_parts_off_their_clip_or_voices() {
    let two = |first, second| Vec::from([live(first, 1), live(second, 1)]);
    assert_eq!(
        refusal(|audio, content| {
            let _ = content.effects.remove(&CueId::Door);
            door_parts(audio, two(EffectVoiceId::V7, EffectVoiceId::V6));
        }),
        Err(Inadmissible::LiveCue)
    );
    assert_eq!(
        refusal(|audio, _| door_parts(audio, Vec::from([live(EffectVoiceId::V7, 1)]))),
        Err(Inadmissible::LivePartShape)
    );
    assert_eq!(
        refusal(|audio, _| door_parts(audio, two(EffectVoiceId::V6, EffectVoiceId::V7))),
        Err(Inadmissible::VoiceOrder)
    );
    assert_eq!(
        refusal(|audio, _| door_parts(
            audio,
            Vec::from([live(EffectVoiceId::V7, 2), PartState::Finished])
        )),
        Err(Inadmissible::LivePart)
    );
    assert_eq!(refusal(reserve_second_voice), Err(Inadmissible::LivePart));
    assert_eq!(
        refusal(|audio, _| {
            audio.groups[SoundGroup::Action].playback = Playback::Active {
                cue: CueId::Beam,
                parts: Vec::from([live(EffectVoiceId::V7, 1)]),
            };
            door_parts(audio, two(EffectVoiceId::V7, EffectVoiceId::V6));
        }),
        Err(Inadmissible::LivePart)
    );
}

fn reserve_second_voice(audio: &mut State, _: &mut Content) {
    let _ = audio.reservations.insert(EffectVoiceId::V6);
    door_parts(
        audio,
        Vec::from([live(EffectVoiceId::V7, 1), live(EffectVoiceId::V6, 1)]),
    );
}
fn assert_silenced_offers() {
    for demo in [DemoPlayback::Inactive, DemoPlayback::Active] {
        for power_bomb in [ExplosionSuppression::Inactive, ExplosionSuppression::Active] {
            let disabled = OfferCurrent {
                sounds: Sounds::Disabled,
                demo,
                power_bomb,
            };
            assert_eq!(disabled.permission(), OfferPermission::Disabled);
        }
    }
}

#[test]
fn an_offer_is_permitted_only_with_sound_on_outside_demo_and_explosion() {
    assert_silenced_offers();
    for (demo, power_bomb, expected) in [
        (
            DemoPlayback::Active,
            ExplosionSuppression::Active,
            OfferPermission::Demo,
        ),
        (
            DemoPlayback::Active,
            ExplosionSuppression::Inactive,
            OfferPermission::Demo,
        ),
        (
            DemoPlayback::Inactive,
            ExplosionSuppression::Active,
            OfferPermission::Explosion,
        ),
        (
            DemoPlayback::Inactive,
            ExplosionSuppression::Inactive,
            OfferPermission::Enabled,
        ),
    ] {
        let current = OfferCurrent {
            sounds: Sounds::Enabled,
            demo,
            power_bomb,
        };
        assert_eq!(current.permission(), expected);
    }
}
#[test]
fn a_touchdown_request_is_the_landing_cue_with_six_allowed() {
    let bank = opening_bank();
    let mut sender = EffectSender::new(
        &bank,
        OfferCurrent {
            demo: DemoPlayback::Active,
            ..OfferCurrent::ENABLED
        },
    );
    let landed = sender.offer(EffectOffer::usual(CueId::Land)).unwrap();
    assert_eq!(landed.cue, CueId::Land);
    assert_eq!(landed.queue, SoundGroup::Contact);
    assert_eq!(landed.allowance, CueAllowance::Six);
    assert_eq!(landed.permission, OfferPermission::Demo);
}
#[test]
fn a_rumble_on_release_still_observes_the_hold() {
    let bank = opening_bank();
    let mut sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    assert_eq!(sender.apply(&[EffectWork::Hold.into()]).unwrap(), []);
    assert_eq!(sender.state().current.sounds, Sounds::Disabled);

    let burst = EffectWork::Offer(EffectOffer::usual(CueId::ShaftExplosion));
    let group = SoundGroup::Ambient;
    let service = SenderWork::Service {
        group,
        reply: Request::Absent,
    };
    let released = sender
        .apply(&[burst.into(), EffectWork::Release.into(), service])
        .unwrap();
    let joined = EffectOfferResult {
        cue: CueId::ShaftExplosion,
        occasion: EffectOccasion::Usual,
        queue: group,
        allowance: CueAllowance::Six,
        waiting: SoundsWaiting::NONE,
        permission: OfferPermission::Enabled,
        result: EffectDisposition::Joined,
    };
    assert_eq!(
        released,
        [EffectOfferResult {
            permission: OfferPermission::Disabled,
            result: EffectDisposition::Disabled,
            ..joined
        }]
    );
    assert_eq!(
        *sender.state(),
        SenderCheckpoint::new(OfferCurrent::ENABLED)
    );
    serve_a_burst(sender, joined);
}

fn serve_a_burst(mut sender: EffectSender, joined: EffectOfferResult) {
    let burst = EffectWork::Offer(EffectOffer::usual(CueId::ShaftExplosion));
    let group = SoundGroup::Ambient;
    let service = SenderWork::Service {
        group,
        reply: Request::Absent,
    };
    let served = sender.apply(&[burst.into(), service]).unwrap();
    assert_eq!(served, [joined]);
    assert_eq!(
        sender.state().senders[group].progress,
        SenderProgress::AwaitCue(CueId::ShaftExplosion)
    );
    assert_eq!(sender.state().senders[group].queue.cues().len(), 0);
    assert_eq!(
        sender.state().request_lines[group],
        Request::Cue(CueId::ShaftExplosion)
    );
}

#[test]
fn admission_refuses_a_saved_reply_identity_other_than_the_resident_one() {
    let audio = new_audio();
    let content = invented_content();
    let resident = audio.resident_music_reply.clone();
    assert_eq!(INVENTED.state(&audio, &content, Some(&resident)), Ok(()));
    let other = ResidentMusicReply {
        original_byte: resident.original_byte.wrapping_add(1),
        ..resident
    };
    assert_eq!(
        INVENTED.state(&audio, &content, Some(&other)),
        Err(Inadmissible::ResidentReply)
    );
}

fn resume_same_content<'a>(content: &'a Content, audio: &State) -> AudioPlayback<'a> {
    let restored = restore(&save(audio));
    let resumed = AudioPlayback::restore(content, INVENTED, restored, None).unwrap();
    assert_eq!(&resumed.state(), audio);
    resumed
}

const JOINED_BEAM: EffectOfferResult = EffectOfferResult {
    cue: CueId::Beam,
    occasion: EffectOccasion::Usual,
    queue: SoundGroup::Action,
    allowance: CueAllowance::Fifteen,
    waiting: SoundsWaiting::NONE,
    permission: OfferPermission::Enabled,
    result: EffectDisposition::Joined,
};

const SERVICE_WITHOUT_TURNS: FrameCadence = FrameCadence {
    effects: EffectCadence::AroundService {
        before: TurnCount::ZERO,
        after: TurnCount::ZERO,
    },
    music: TurnCount::ZERO,
};

const QUIET: FrameCadence = FrameCadence {
    effects: EffectCadence::WithoutService(TurnCount::ZERO),
    music: TurnCount::ZERO,
};

#[test]
fn an_offer_without_a_clip_restores_until_the_driver_consumes_it() {
    let content = invented_content();
    let audio = AudioPlayback::restore(&content, INVENTED, new_audio(), None).unwrap();
    let queued = queue_contact_silence(audio);
    let delivered = deliver_contact_silence(resume_same_content(&content, &queued.state()));
    let staged = stage_contact_silence(resume_same_content(&content, &delivered.state()));
    refuse_missing_clip(&content, staged);
}

fn queue_contact_silence(mut audio: AudioPlayback<'_>) -> AudioPlayback<'_> {
    let silence = CueId::ContactSilence;
    let offer = EffectWork::Offer(EffectOffer::new(silence, EffectOccasion::Blackout));
    let beam = EffectWork::Offer(EffectOffer::usual(CueId::Beam));
    let queued = audio.play(&[offer, beam], QUIET).unwrap();
    assert_eq!(
        queued.offers,
        [
            EffectOfferResult {
                cue: CueId::ContactSilence,
                occasion: EffectOccasion::Blackout,
                queue: SoundGroup::Contact,
                allowance: CueAllowance::Fifteen,
                waiting: SoundsWaiting::NONE,
                permission: OfferPermission::Enabled,
                result: EffectDisposition::Joined,
            },
            JOINED_BEAM,
        ]
    );
    assert_eq!(queued.service.into_array(), [None; 3]);
    assert_eq!(
        audio.state().sender.senders[SoundGroup::Contact]
            .queue
            .cues(),
        &VecDeque::from([silence])
    );
    audio
}

fn deliver_contact_silence(mut audio: AudioPlayback<'_>) -> AudioPlayback<'_> {
    let contact = SoundGroup::Contact;
    let delivered = audio.play(&[], SERVICE_WITHOUT_TURNS).unwrap();
    assert_eq!(
        delivered.service[contact],
        Some(Request::Cue(CueId::ContactSilence))
    );
    assert_eq!(audio.state().groups[contact].staged, Request::Absent);
    audio
}

fn stage_contact_silence(mut audio: AudioPlayback<'_>) -> AudioPlayback<'_> {
    let contact = SoundGroup::Contact;
    let silence = CueId::ContactSilence;
    let effect = FrameCadence {
        effects: EffectCadence::WithoutService(TurnCount::ONE),
        ..QUIET
    };
    let _ = audio.play(&[], effect).unwrap();
    assert_eq!(
        audio.state().sender.request_lines[contact],
        Request::Cue(silence)
    );
    assert_eq!(audio.state().groups[contact].staged, Request::Cue(silence));
    assert_eq!(audio.state().groups[contact].playback, Playback::Empty);
    audio
}

fn refuse_missing_clip(content: &Content, mut audio: AudioPlayback<'_>) {
    use sound::frame::AudioFrameError;

    let before = audio.state();
    let mut same_bank = resume_same_content(content, &audio.state());
    let footstep = EffectWork::Offer(EffectOffer::usual(CueId::Footstep));
    let work = [footstep, EffectWork::Hold];
    let refusal = Err(AudioFrameError::MissingClip {
        group: SoundGroup::Contact,
        cue: CueId::ContactSilence,
    });
    assert_eq!(audio.play(&work, EVERY_FRAME), refusal);
    assert_eq!(audio.state(), before);
    assert_eq!(same_bank.play(&work, EVERY_FRAME), refusal);
    assert_eq!(same_bank.into_state(), before);
}

enum ActionRequestSlot {
    Staged,
    Handled,
    Reply,
}

impl ActionRequestSlot {
    fn with_request(self, state: State, request: Request) -> State {
        State {
            groups: state.groups.map(|group, saved| match group {
                SoundGroup::Ambient | SoundGroup::Contact => saved,
                SoundGroup::Action => match self {
                    Self::Staged => GroupState {
                        staged: request,
                        ..saved
                    },
                    Self::Handled => GroupState {
                        handled: request,
                        ..saved
                    },
                    Self::Reply => GroupState {
                        reply: request,
                        ..saved
                    },
                },
            }),
            ..state
        }
    }
}

#[test]
fn the_playback_boundary_refuses_a_contact_request_on_action() {
    let content = invented_content();
    let contact = Request::Cue(CueId::Footstep);
    let baseline = new_audio();

    let staged = ActionRequestSlot::Staged.with_request(baseline.clone(), contact);
    assert_eq!(
        AudioPlayback::restore(&content, INVENTED, staged, None).unwrap_err(),
        Inadmissible::RequestFamily
    );

    let handled = ActionRequestSlot::Handled.with_request(baseline.clone(), contact);
    assert_eq!(
        AudioPlayback::restore(&content, INVENTED, handled, None).unwrap_err(),
        Inadmissible::RequestFamily
    );

    let reply = ActionRequestSlot::Reply.with_request(baseline, contact);
    assert_eq!(
        AudioPlayback::restore(&content, INVENTED, reply, None).unwrap_err(),
        Inadmissible::RequestFamily
    );
}

#[test]
fn a_partial_voice_allocation_refuses_the_frame() {
    use sound::frame::AudioFrameError;

    let content = invented_content();
    let group = SoundGroup::Contact;
    let state = {
        let prepared = audio_with_contact(ContactCheckpoint::Prepared {
            cue: CueId::Door,
            staged: Request::Absent,
        });
        State {
            reservations: BTreeSet::from([
                EffectVoiceId::V7,
                EffectVoiceId::V6,
                EffectVoiceId::V5,
                EffectVoiceId::V4,
                EffectVoiceId::V3,
            ]),
            ..prepared
        }
    };
    let mut audio = AudioPlayback::restore(&content, INVENTED, state.clone(), None).unwrap();
    assert_eq!(
        audio.play(&[], EVERY_FRAME),
        Err(AudioFrameError::InsufficientVoices {
            group,
            cue: CueId::Door
        })
    );
    assert_eq!(audio.into_state(), state);
}

#[test]
fn held_effect_service_clears_lines_and_keeps_the_waiting_cues_and_progress() {
    let content = invented_content();
    let group = SoundGroup::Action;
    let state = invented_audio(&ActionCheckpoint::AwaitingSpin, ContactCheckpoint::Quiet);
    let mut audio = AudioPlayback::restore(&content, INVENTED, state, None).unwrap();
    let beam = EffectWork::Offer(EffectOffer::usual(CueId::Beam));

    let reports = audio
        .play(
            &[beam],
            FrameCadence {
                effects: EffectCadence::AroundHeldService {
                    before: TurnCount::ONE,
                    after: TurnCount::ONE,
                },
                music: TurnCount::ZERO,
            },
        )
        .unwrap();

    let sender = &audio.state().sender;
    assert_eq!(reports.offers, [JOINED_BEAM]);
    assert_eq!(
        sender.senders[group].progress,
        SenderProgress::AwaitInterruptedClear
    );
    assert_eq!(reports.service.into_array(), [Some(Request::Absent); 3]);
    assert_eq!(
        sender.senders[group].queue.cues(),
        &VecDeque::from([CueId::Beam])
    );
    assert_eq!(sender.request_lines[group], Request::Absent);
    let driver = &audio.state().groups[group];
    assert_eq!(driver.staged, Request::Absent);
    assert_eq!(driver.reply, Request::Cue(CueId::PlainSpin));
}

#[test]
fn a_protected_effect_acknowledges_a_cue_it_does_not_select() {
    let content = invented_content();
    let group = SoundGroup::Contact;
    let state = audio_with_contact(ContactCheckpoint::Prepared {
        cue: CueId::Door,
        staged: Request::Cue(CueId::ContactSilence),
    });
    let mut audio = AudioPlayback::restore(&content, INVENTED, state, None).unwrap();
    let _ = audio.play(&[], EVERY_FRAME).unwrap();
    let driver = &audio.state().groups[group];
    assert_eq!(driver.reply, Request::Cue(CueId::ContactSilence));
    assert_eq!(driver.playback.active_cue(), Some(CueId::Door));
    let _ = AudioPlayback::restore(&content, INVENTED, audio.into_state(), None).unwrap();
}

const ACKNOWLEDGE: FrameCadence = FrameCadence {
    effects: EffectCadence::AroundService {
        before: TurnCount::ONE,
        after: TurnCount::ZERO,
    },
    music: TurnCount::ZERO,
};

#[test]
fn playback_uses_one_published_reply_and_keeps_delay_through_a_held_service() {
    let content = invented_content();
    let audio = AudioPlayback::restore(&content, INVENTED, new_audio(), None).unwrap();
    let held = hold_published_spin(audio);
    clear_after_hold(resume_same_content(&content, &held.state()));
}

fn hold_published_spin(mut audio: AudioPlayback<'_>) -> AudioPlayback<'_> {
    let group = SoundGroup::Action;
    let spin = EffectWork::Offer(EffectOffer::usual(CueId::PlainSpin));
    let beam = EffectWork::Offer(EffectOffer::usual(CueId::Beam));
    assert_eq!(
        audio.play(&[spin, beam], EVERY_FRAME).unwrap().service[group],
        Some(Request::Cue(CueId::PlainSpin))
    );
    assert_eq!(
        audio.state().sender.senders[group].progress,
        SenderProgress::AwaitCue(CueId::PlainSpin)
    );
    assert_eq!(audio.state().groups[group].reply, Request::Absent);
    assert_eq!(audio.play(&[], ACKNOWLEDGE).unwrap().service[group], None);
    assert_eq!(
        audio.state().sender.senders[group].progress,
        SenderProgress::ClearDelay(positive(2))
    );
    assert_eq!(
        audio.state().groups[group].reply,
        Request::Cue(CueId::PlainSpin)
    );
    keep_held_delay(audio)
}

fn keep_held_delay(mut audio: AudioPlayback<'_>) -> AudioPlayback<'_> {
    let held = FrameCadence {
        effects: EffectCadence::AroundHeldService {
            before: TurnCount::ZERO,
            after: TurnCount::ONE,
        },
        music: TurnCount::ZERO,
    };
    assert_eq!(
        audio.play(&[], held).unwrap().service.into_array(),
        [Some(Request::Absent); 3]
    );
    assert_eq!(
        audio.state().sender.senders[SoundGroup::Action].progress,
        SenderProgress::ClearDelay(positive(2))
    );
    audio
}

fn clear_after_hold(mut audio: AudioPlayback<'_>) {
    let group = SoundGroup::Action;
    let ordinary = SERVICE_WITHOUT_TURNS;
    assert_eq!(audio.play(&[], ordinary).unwrap().service[group], None);
    assert_eq!(
        audio.state().sender.senders[group].progress,
        SenderProgress::ClearDelay(positive(1))
    );
    assert_eq!(
        audio.play(&[], ordinary).unwrap().service[group],
        Some(Request::Absent)
    );
    assert_eq!(
        audio.state().sender.senders[group].progress,
        SenderProgress::AwaitClear
    );
    assert_eq!(
        audio.play(&[], ordinary).unwrap().service[group],
        Some(Request::Absent)
    );
    assert_eq!(
        audio.state().sender.senders[group].progress,
        SenderProgress::AwaitClear
    );
    assert_eq!(
        audio.play(&[], ACKNOWLEDGE).unwrap().service[group],
        Some(Request::Cue(CueId::Beam))
    );
}

fn sampled_door_work() -> [SenderWork; 5] {
    let door = EffectOffer::usual(CueId::Door);
    [
        EffectWork::Hold.into(),
        EffectWork::SampledOffer {
            offer: door,
            current: OfferCurrent::ENABLED,
        }
        .into(),
        EffectWork::Release.into(),
        EffectWork::SampledOffer {
            offer: door,
            current: OfferCurrent {
                demo: DemoPlayback::Active,
                ..OfferCurrent::ENABLED
            },
        }
        .into(),
        EffectWork::Offer(door).into(),
    ]
}

#[test]
fn sampled_permission_applies_to_one_offer_and_cannot_release_a_passage_hold() {
    let bank = opening_bank();
    let mut sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    let reports = sender.apply(&sampled_door_work()).unwrap();
    assert_eq!(
        reports
            .iter()
            .map(|report| report.permission)
            .collect::<Vec<_>>(),
        [
            OfferPermission::Disabled,
            OfferPermission::Demo,
            OfferPermission::Enabled
        ]
    );
    assert_eq!(sender.state().current, OfferCurrent::ENABLED);
    assert_eq!(
        sender.state().senders[SoundGroup::Contact].queue.cues(),
        &VecDeque::from([CueId::Door])
    );
}

#[test]
fn effect_catalogue_contains_the_authored_cues() {
    let expected = BTreeSet::from([
        CueId::BackgroundSilence,
        CueId::Beam,
        CueId::Door,
        CueId::Footstep,
        CueId::Land,
        CueId::PlainSpin,
        CueId::SamusSilence,
        CueId::SpinEnded,
    ]);
    let actual = BTreeSet::from_iter(invented_effects(ep(1)).into_keys());

    assert_eq!(actual, expected);
}
