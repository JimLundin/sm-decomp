#![cfg(test)]
use sound::frame::{self, EffectCadence, FrameCadence, TurnCount};
use sound::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
fn invented_content() -> Content {
    let ordinary = EffectClip {
        parts: Vec::from([EffectPartContent {
            spans: Vec::from([EffectSpan {
                duration: EffectTurns(positive(20)),
                pitch: ep(24),
                timbre: TimbreId(0),
                motion: None,
            }]),
            loop_start: None,
        }]),
    };
    let door = EffectClip {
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
    };
    let effects = BTreeMap::from([
        (CueId::Footstep, ordinary.clone()),
        (CueId::Spin, ordinary.clone()),
        (CueId::EndSpin, ordinary.clone()),
        (CueId::Land, ordinary.clone()),
        (CueId::Beam, ordinary.clone()),
        (CueId::SamusSilence, ordinary.clone()),
        (CueId::BackgroundSilence, ordinary),
        (CueId::Door, door),
    ]);
    let track = TrackContent {
        phrases: Vec::from([
            Vec::from([
                MusicEvent::Timing {
                    duration: MusicTurns(positive(4)),
                    articulation: Some(Articulation {
                        ratio: 128,
                        strength: 64,
                    }),
                },
                MusicEvent::Tone(mp(24)),
                MusicEvent::Repeat {
                    phrase: 1,
                    count: positive(2),
                },
                MusicEvent::Complete,
            ]),
            Vec::from([
                MusicEvent::Ramp {
                    turns: positive(3),
                    target: 10,
                },
                MusicEvent::Sustain,
                MusicEvent::Complete,
            ]),
        ]),
    };
    Content {
        effects,
        tracks: Vec::from([track.clone(), track]),
    }
}
fn invented_song() -> SongState {
    let track = TrackState {
        position: TrackPosition::Root { cursor: 0 },
        note: MusicTurns(positive(1)),
        release: 0,
        duration: MusicTurns(positive(4)),
        articulation: 128,
        pitch: mp(24),
        loudness: Loudness(2560),
        ramp: None,
        timbre: TimbreId(0),
        offset: PitchOffset::Zero,
        strength: 64,
    };
    SongState {
        tracks: Vec::from([track.clone(), track]),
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
fn ready() -> SenderState {
    SenderState {
        queue: CueQueue::default(),
        progress: SenderProgress::Ready,
    }
}
fn new_audio() -> State {
    let resident = ResidentMusicReply {
        identity: "ordinary caller arrangement".into(),
        original_byte: 42,
    };
    State {
        senders: enum_map::enum_map! {
            SoundGroup::Action => ready(),
            SoundGroup::Ambient => ready(),
            SoundGroup::Contact => ready(),
        },
        request_lines: enum_map::enum_map! {
            SoundGroup::Action => Request::Absent,
            SoundGroup::Ambient => Request::Absent,
            SoundGroup::Contact => Request::Absent,
        },
        groups: enum_map::enum_map! {
            SoundGroup::Action => quiet_group(vec![ReleaseMemory::Inactive]),
            SoundGroup::Ambient => quiet_group(vec![ReleaseMemory::Inactive]),
            SoundGroup::Contact => quiet_group(vec![ReleaseMemory::Inactive, ReleaseMemory::Active(positive(2))]),
        },
        song: invented_song(),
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
    let spin = Offer {
        cue: CueId::Spin,
        allowance: QueueAllowance::Three,
        permission: OfferPermission::Enabled,
    };
    let mut audio = new_audio();
    frame::play(&mut audio, &content, &[spin], EVERY_FRAME);
    assert_eq!(
        audio.request_lines[SoundGroup::Action],
        Request::Cue(CueId::Spin)
    );
    assert_eq!(
        audio.senders[SoundGroup::Action].progress,
        SenderProgress::AwaitCue(CueId::Spin)
    );
    let mut restored: State = restore(&save(&audio));
    assert_eq!(restored, audio);
    for _ in 0..6 {
        frame::play(&mut restored, &content, &[], EVERY_FRAME);
        frame::play(&mut audio, &content, &[], EVERY_FRAME);
    }
    assert_eq!(restored, audio);
    assert_eq!(
        restored.senders[SoundGroup::Action].progress,
        SenderProgress::Ready
    );
    assert_eq!(restored.groups[SoundGroup::Action].reply, Request::Absent);
    assert_eq!(
        restored.groups[SoundGroup::Action].playback.owned_voices(),
        BTreeSet::from([EffectVoiceId::V7])
    );
    assert_eq!(restored.music_reply, restored.resident_music_reply);
    assert_eq!(restored.music_reply.original_byte, 42);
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
    let mut audio = new_audio();
    audio.senders[SoundGroup::Action].queue = CueQueue::try_from(VecDeque::from(Vec::from_iter(
        std::iter::repeat_n(CueId::Spin, QUEUE_CAPACITY),
    )))
    .expect("full queue");
    let restored: State = restore(&save(&audio));
    assert_eq!(restored, audio);
    assert_eq!(
        CueQueue::try_from(VecDeque::from(vec![CueId::Spin; QUEUE_CAPACITY + 1])),
        Err(QueueOverfull)
    );
    let offer = Offer {
        cue: CueId::EndSpin,
        allowance: QueueAllowance::Fifteen,
        permission: OfferPermission::Enabled,
    };
    let quiet = FrameCadence {
        effects: EffectCadence::WithoutService(TurnCount::ZERO),
        music: TurnCount::ZERO,
    };
    frame::play(&mut audio, &content, &[offer], quiet);
    assert_eq!(audio, restored);
}

fn restore_pitch<T>(original: &T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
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
        let mut content = invented_content();
        content.tracks[0].phrases[0][1] = MusicEvent::Sustain;
        content.tracks[1].phrases[0][1] = MusicEvent::Tone(mp(pitch));
        let content = restore_pitch(&content);
        let mut audio = new_audio();
        audio.song.tracks[0].pitch = mp(pitch);
        frame::play(&mut audio, &content, &[], one_music_turn);
        assert_eq!(audio.song.tracks[0].pitch, mp(pitch));
        assert_eq!(audio.song.tracks[1].pitch, mp(pitch));
        let mut restored = restore_pitch(&audio);
        frame::play(&mut restored, &content, &[], one_music_turn);
        frame::play(&mut audio, &content, &[], one_music_turn);
        assert_eq!(restored, audio);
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
        let mut content = invented_content();
        content
            .effects
            .get_mut(&CueId::Spin)
            .expect("spin clip")
            .parts[0]
            .spans[0]
            .pitch = ep(pitch);
        let content = restore_pitch(&content);
        let mut audio = new_audio();
        audio.request_lines[SoundGroup::Action] = Request::Cue(CueId::Spin);
        let action = &mut audio.groups[SoundGroup::Action];
        action.staged = Request::Cue(CueId::Spin);
        action.handled = action.staged;
        action.history[0] = ReleaseMemory::Active(positive(2));
        action.playback = Playback::Active {
            cue: CueId::Spin,
            parts: Vec::from([PartState::Live(LivePart {
                voice: EffectVoiceId::V7,
                cursor: 1,
                instruction: 0,
                pitch: ep(pitch),
                fraction: 31,
                motion: None,
            })]),
        };
        frame::play(&mut audio, &content, &[], one_effect_turn);
        let mut restored = restore_pitch(&audio);
        frame::play(&mut restored, &content, &[], one_effect_turn);
        frame::play(&mut audio, &content, &[], one_effect_turn);
        assert_eq!(restored, audio);
    }
}
const INVENTED: Admission = Admission {
    timbres: 1,
    echo_delay: 2,
};
fn refusal(change: impl FnOnce(&mut State, &mut Content)) -> Result<(), Inadmissible> {
    let (mut audio, mut content) = (new_audio(), invented_content());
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
    audio.groups[SoundGroup::Contact].playback = Playback::Active {
        cue: CueId::Door,
        parts,
    };
}
#[test]
fn the_invented_content_and_state_are_admitted() {
    assert_eq!(INVENTED.content(&invented_content()), Ok(()));
    assert_eq!(refusal(|_, _| {}), Ok(()));
    assert_eq!(
        refusal(|audio, _| door_parts(
            audio,
            vec![live(EffectVoiceId::V7, 1), PartState::Finished]
        )),
        Ok(())
    );
}
#[test]
fn admission_refuses_a_song_graph_outside_its_shape() {
    let refused = |change: fn(&mut TrackContent)| {
        refusal(|_, content| change(&mut content.tracks[0])) == Err(Inadmissible::SongGraph)
    };
    assert!(refused(|track| track.phrases.clear()));
    assert!(refused(|track| drop(track.phrases[0].remove(1))));
    assert!(refused(|track| track.phrases[0].truncate(3)));
    assert!(refused(|track| drop(track.phrases[1].remove(1))));
    assert!(refused(|track| track.phrases[0][2] = MusicEvent::Repeat {
        phrase: 2,
        count: positive(2)
    }));
    assert!(refused(|track| track.phrases[1].insert(
        0,
        MusicEvent::Repeat {
            phrase: 1,
            count: positive(2)
        }
    )));
    assert!(refused(|track| track.phrases[1].insert(
        0,
        MusicEvent::Timing {
            duration: MusicTurns(positive(4)),
            articulation: None
        }
    )));
    assert!(refused(
        |track| track.phrases[1][0] = MusicEvent::Timbre(TimbreId(1))
    ));
    assert!(refused(|track| track.phrases[1][0] = MusicEvent::EchoMix {
        voices: BTreeSet::new(),
        left: 128,
        right: 0
    }));
    assert!(refused(|track| track.phrases[1][0] =
        MusicEvent::EchoSpace {
            delay: 3,
            feedback: 0,
            filter: 0
        }));
}
#[test]
fn admission_refuses_effect_content_beyond_its_group_or_timbres() {
    let refused = |change: fn(&mut EffectClip)| {
        refusal(|_, content| {
            let clip = content
                .effects
                .get_mut(&CueId::Door)
                .expect("invented door clip");
            change(clip);
        }) == Err(Inadmissible::EffectContent)
    };
    assert!(refused(|clip| clip.parts.clear()));
    assert!(refused(|clip| clip.parts.push(clip.parts[0].clone())));
    assert!(refused(|clip| clip.parts[0].spans.clear()));
    assert!(refused(|clip| clip.parts[0].loop_start = Some(1)));
    assert!(refused(|clip| clip.parts[0].spans[0].timbre = TimbreId(1)));
    assert!(refused(|clip| clip.parts[0].spans[0].pitch = ep(14)));
    assert_eq!(
        refusal(|_, content| {
            let door = content.effects[&CueId::Door].clone();
            content.effects.insert(CueId::Beam, door);
        }),
        Err(Inadmissible::EffectContent)
    );
}
#[test]
fn admission_refuses_a_saved_song_off_its_graph_or_mix() {
    let refused = |change: fn(&mut SongState)| {
        refusal(|audio, _| change(&mut audio.song)) == Err(Inadmissible::SavedSong)
    };
    assert!(refused(|song| song.tracks.truncate(1)));
    assert!(refused(|song| song.mix.echo_delay = 3));
    assert!(refused(|song| song.mix.feedback = 128));
    assert!(refused(|song| song.mix.filter = 1));
    assert!(refused(|song| song.mix.echo_left = 127 * 256 + 1));
    assert!(refused(|song| song.mix.echo_right = 127 * 256 + 1));
    assert!(refused(|song| song.tracks[0].timbre = TimbreId(1)));
    assert!(refused(
        |song| song.tracks[0].position = TrackPosition::Root { cursor: 4 }
    ));
    let repeated = |remaining, continuation| TrackPosition::Repeated {
        phrase: 1,
        cursor: 0,
        remaining: positive(remaining),
        continuation,
    };
    assert_eq!(
        refusal(|audio, _| {
            audio.song.mix.echo_left = 127 * 256;
            audio.song.tracks[0].position = repeated(2, 3);
        }),
        Ok(())
    );
    for position in [repeated(3, 3), repeated(2, 2), repeated(2, 0)] {
        assert_eq!(
            refusal(|audio, _| audio.song.tracks[0].position = position),
            Err(Inadmissible::SavedSong)
        );
    }
}
#[test]
fn admission_refuses_a_queued_or_awaited_cue_of_another_group() {
    assert_eq!(
        refusal(|audio, _| audio.senders[SoundGroup::Action].queue.push(CueId::Land)),
        Err(Inadmissible::SenderGroup)
    );
    assert_eq!(
        refusal(|audio, _| {
            audio.senders[SoundGroup::Action].progress = SenderProgress::AwaitCue(CueId::Land);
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
        refusal(|audio, _| audio.request_lines[SoundGroup::Action] = Request::Cue(CueId::Land)),
        Err(Inadmissible::RequestFamily)
    );
    let shaft = Request::Cue(CueId::ShaftExplosion);
    assert_eq!(
        refusal(|audio, _| audio.groups[SoundGroup::Ambient].staged = shaft),
        Err(Inadmissible::RequestFamily)
    );
    assert_eq!(
        refusal(|audio, content| {
            let clip = content.effects[&CueId::Land].clone();
            content.effects.insert(CueId::ShaftExplosion, clip);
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
            content.effects.remove(&CueId::Door);
            door_parts(audio, two(EffectVoiceId::V7, EffectVoiceId::V6));
        }),
        Err(Inadmissible::LiveCue)
    );
    assert_eq!(
        refusal(|audio, _| door_parts(audio, vec![live(EffectVoiceId::V7, 1)])),
        Err(Inadmissible::LivePartShape)
    );
    assert_eq!(
        refusal(|audio, _| door_parts(audio, two(EffectVoiceId::V6, EffectVoiceId::V7))),
        Err(Inadmissible::VoiceOrder)
    );
    assert_eq!(
        refusal(|audio, _| door_parts(
            audio,
            vec![live(EffectVoiceId::V7, 2), PartState::Finished]
        )),
        Err(Inadmissible::LivePart)
    );
    assert_eq!(
        refusal(|audio, _| {
            audio.reservations.insert(EffectVoiceId::V6);
            door_parts(audio, two(EffectVoiceId::V7, EffectVoiceId::V6));
        }),
        Err(Inadmissible::LivePart)
    );
    assert_eq!(
        refusal(|audio, _| {
            audio.groups[SoundGroup::Action].playback = Playback::Active {
                cue: CueId::Beam,
                parts: vec![live(EffectVoiceId::V7, 1)],
            };
            door_parts(audio, two(EffectVoiceId::V7, EffectVoiceId::V6));
        }),
        Err(Inadmissible::LivePart)
    );
}
#[test]
fn an_offer_is_permitted_only_with_sound_on_outside_demo_and_explosion() {
    let current = |sounds, demo, power_bomb| {
        OfferCurrent {
            sounds,
            demo,
            power_bomb,
        }
        .permission()
    };
    for demo in [DemoPlayback::Inactive, DemoPlayback::Active] {
        for blast in [ExplosionSuppression::Inactive, ExplosionSuppression::Active] {
            assert_eq!(
                current(Sounds::Disabled, demo, blast),
                OfferPermission::Disabled
            );
        }
        assert_eq!(
            current(
                Sounds::Enabled,
                DemoPlayback::Active,
                ExplosionSuppression::Active
            ),
            OfferPermission::Demo
        );
    }
    assert_eq!(
        current(
            Sounds::Enabled,
            DemoPlayback::Active,
            ExplosionSuppression::Inactive
        ),
        OfferPermission::Demo
    );
    assert_eq!(
        current(
            Sounds::Enabled,
            DemoPlayback::Inactive,
            ExplosionSuppression::Active
        ),
        OfferPermission::Explosion
    );
    assert_eq!(
        current(
            Sounds::Enabled,
            DemoPlayback::Inactive,
            ExplosionSuppression::Inactive
        ),
        OfferPermission::Enabled
    );
}
#[test]
fn a_touchdown_request_is_the_landing_cue_with_six_allowed() {
    let touchdown = types::SoundRequest {
        identity: types::SoundIdentity::SamusLandedOrWallJumped,
        library: types::SoundLibrary::Library3,
        queue_allowance: types::QueueAllowance(6),
    };
    assert_eq!(
        Offer::produced(touchdown, OfferPermission::Demo),
        Some(Offer {
            cue: CueId::Land,
            allowance: QueueAllowance::Six,
            permission: OfferPermission::Demo,
        })
    );
    let others = [
        types::SoundRequest {
            identity: types::SoundIdentity::SamusLandedHard,
            ..touchdown
        },
        types::SoundRequest {
            library: types::SoundLibrary::Samus,
            ..touchdown
        },
        types::SoundRequest {
            queue_allowance: types::QueueAllowance(15),
            ..touchdown
        },
    ];
    for other in others {
        assert_eq!(Offer::produced(other, OfferPermission::Enabled), None);
    }
}
#[test]
fn a_rumble_on_release_still_observes_the_hold() {
    let quiet = RumbleTurn {
        hold: RumbleHold::Unchanged,
        cue: RumbleCue::Quiet,
        release: RumbleRelease::Unchanged,
        reply: None,
    };
    let mut sender = RumbleSender::ready(Sounds::Enabled);
    assert_eq!(
        sender.turn(RumbleTurn {
            hold: RumbleHold::Hold,
            ..quiet
        }),
        None
    );
    assert_eq!(sender.permission, Sounds::Disabled);

    let released = sender.turn(RumbleTurn {
        cue: RumbleCue::Burst,
        release: RumbleRelease::LetThrough,
        reply: Some(Request::Absent),
        ..quiet
    });
    assert_eq!(
        released.map(|offer| offer.permission),
        Some(OfferPermission::Disabled)
    );
    assert_eq!(sender, RumbleSender::ready(Sounds::Enabled));

    let served = sender.turn(RumbleTurn {
        cue: RumbleCue::Burst,
        reply: Some(Request::Absent),
        ..quiet
    });
    assert_eq!(
        served,
        Some(Offer {
            cue: CueId::ShaftExplosion,
            allowance: QueueAllowance::Six,
            permission: OfferPermission::Enabled,
        })
    );
    assert_eq!(
        sender.sender.progress,
        SenderProgress::AwaitCue(CueId::ShaftExplosion)
    );
    assert!(sender.sender.queue.cues().is_empty());
    assert_eq!(sender.request, Request::Cue(CueId::ShaftExplosion));
}
#[test]
fn admission_refuses_a_saved_reply_identity_other_than_the_resident_one() {
    let (audio, content) = (new_audio(), invented_content());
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
