use core::num::Wrapping;
use player::pose::{Body, Pose};
use sound::frame::{EffectCadence, FrameCadence, TurnCount};
use sound::{
    Content, CueAllowance, CueId, EffectBank, EffectBankRow, EffectClip, EffectOccasion,
    EffectPartContent, EffectPitch, EffectSpan, EffectTurns, EffectVoiceId, GroupState, LivePart,
    Loudness, MusicEvent, MusicTurns, MusicalPitch, OfferCurrent, PartState, PitchOffset, Playback,
    ReleaseMemory, Request, ResidentMusicReply, SenderCheckpoint, SongMix, SongState, SoundGroup,
    State, TimbreId, TrackContent, TrackPosition, TrackState,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;
use types::Pair;

pub(in crate::production) fn samus() -> player::movement::Samus {
    let pose = Pose {
        body: Body::Upright,
        action: player::pose::Action::Falling,
        facing: types::Facing::Right,
        aim: player::pose::Aim::Forward,
        gun: player::pose::Gun::Stowed,
        legs: player::pose::Legs::Together,
    };
    player::movement::Samus {
        position: Pair {
            x: Wrapping(100 * 65536),
            y: Wrapping(100 * 65536),
        },
        pose,
        run: player::movement::Run {
            speed: Wrapping(0),
            way: types::Side::Right,
            carry: player::movement::Carry::FollowsPad,
            dash: Wrapping(0),
            dashing: player::movement::Dashing::Off,
        },
        vertical: player::movement::Vertical {
            speed: Wrapping(0),
            phase: player::movement::Phase::Falling,
            bounces: player::movement::Bounces::None,
        },
        choices: player::movement::Choices::starting_in(pose),
        seat: player::movement::Seat::Unseated,
        jump_held: player::movement::JumpHeld::NONE,
        knockback: player::movement::Knockback::spent(types::Side::Right),
        getaway: player::movement::Getaway::Idle,
        getaway_release_speed: None,
        pending_proposal: None,
    }
}

pub(in crate::production) fn audio_system_content(
    audio: crate::production::audio::Content,
) -> crate::production::Content {
    crate::production::Content {
        audio: Some(Box::new(audio)),
        ..crate::production::Content::default()
    }
}

pub(in crate::production) fn admit_audio(
    state: sound::State,
    content: crate::production::audio::Content,
) -> Result<crate::production::Production, crate::production::AdmissionFault> {
    use crate::production::{Production, Rules, System};
    Production::admit_world(
        crate::State {
            audio: Some(Box::new(state)),
            ..crate::State::default()
        },
        types::set_of([System::Audio]),
        audio_system_content(content),
        Rules::default(),
    )
}

fn one_span_clip() -> EffectClip {
    EffectClip {
        parts: Vec::from([EffectPartContent {
            spans: Vec::from([EffectSpan {
                duration: EffectTurns(NonZeroU8::MIN),
                pitch: EffectPitch::new(71).unwrap(),
                timbre: TimbreId(0),
                motion: None,
            }]),
            loop_start: None,
        }]),
    }
}

pub(in crate::production) fn audio_content() -> crate::production::audio::Content {
    let clip = one_span_clip();
    crate::production::audio::Content::checked(
        Content {
            effect_bank: EffectBank::new([
                EffectBankRow::new(
                    CueId::Beam,
                    SoundGroup::Action,
                    EffectOccasion::Usual,
                    CueAllowance::Fifteen,
                ),
                EffectBankRow::new(
                    CueId::Land,
                    SoundGroup::Contact,
                    EffectOccasion::Usual,
                    CueAllowance::Six,
                ),
                EffectBankRow::new(
                    CueId::Door,
                    SoundGroup::Contact,
                    EffectOccasion::Usual,
                    CueAllowance::Six,
                ),
            ])
            .unwrap(),
            effects: BTreeMap::from([(CueId::Beam, clip.clone()), (CueId::Land, clip)]),
            tracks: Vec::from_iter(std::iter::repeat_n(
                TrackContent {
                    phrases: Vec::from([Vec::from([MusicEvent::Sustain, MusicEvent::Complete])]),
                },
                2,
            )),
        },
        1,
        2,
    )
    .unwrap()
}

pub(in crate::production) const fn silent_cadence() -> FrameCadence {
    FrameCadence {
        effects: EffectCadence::WithoutService(TurnCount::ZERO),
        music: TurnCount::ZERO,
    }
}

pub(in crate::production) const fn busy_cadence() -> FrameCadence {
    FrameCadence {
        effects: EffectCadence::AroundService {
            before: TurnCount::ONE,
            after: TurnCount::ONE,
        },
        music: TurnCount::ONE,
    }
}

pub(in crate::production) fn song(master: u16) -> SongState {
    let one = NonZeroU8::new(1).unwrap();
    let track = TrackState {
        position: TrackPosition::Root { cursor: 0 },
        note: MusicTurns(one),
        release: 0,
        duration: MusicTurns(one),
        articulation: 128,
        pitch: MusicalPitch::new(24).unwrap(),
        loudness: Loudness(2560),
        ramp: None,
        timbre: TimbreId(0),
        offset: PitchOffset::Zero,
        strength: 64,
    };
    SongState {
        tracks: Vec::from_iter(std::iter::repeat_n(track, 2)),
        mix: SongMix {
            master: Loudness(master),
            percussion: 0,
            echo_voices: BTreeSet::new(),
            echo_left: 0,
            echo_right: 0,
            echo_delay: 2,
            feedback: 0,
            filter: 0,
            echo_enabled: sound::EchoWrites::Disabled,
        },
    }
}

fn saved_action(pitch: EffectPitch) -> GroupState {
    let cue = CueId::Beam;
    let request = Request::Cue(cue);
    GroupState {
        history: Vec::from([ReleaseMemory::Active(NonZeroU8::MIN)]),
        handled: request,
        staged: request,
        reply: request,
        playback: Playback::Active {
            cue,
            parts: Vec::from([PartState::Live(LivePart {
                voice: EffectVoiceId::V7,
                cursor: 1,
                instruction: 1,
                pitch,
                fraction: 0,
                motion: None,
            })]),
        },
    }
}

fn group(parts: usize) -> GroupState {
    GroupState {
        history: Vec::from_iter(std::iter::repeat_n(ReleaseMemory::Inactive, parts)),
        handled: Request::Absent,
        staged: Request::Absent,
        reply: Request::Absent,
        playback: Playback::Empty,
    }
}

pub(in crate::production) fn transport() -> State {
    transport_with_action(SenderCheckpoint::new(OfferCurrent::ENABLED), None)
}

pub(crate) fn transport_with_action(
    sender: SenderCheckpoint,
    action: Option<EffectPitch>,
) -> State {
    let reply = ResidentMusicReply {
        identity: "invented arrangement".into(),
        original_byte: 42,
    };
    State {
        sender,
        groups: enum_map::enum_map! {
            SoundGroup::Action => match action { Some(pitch) => saved_action(pitch), None => group(1) },
            SoundGroup::Ambient => group(1),
            SoundGroup::Contact => group(2),
        },
        song: song(1000),
        music_reply: reply.clone(),
        resident_music_reply: reply,
        reservations: BTreeSet::new(),
    }
}
