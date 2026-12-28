use super::turn;
use crate::audio::{
    EchoWrites, Loudness, MusicEvent, MusicTurns, PitchOffset, SongMix, SongState, TimbreId,
    TrackContent, TrackPosition, TrackState,
};
use crate::pitch::MusicalPitch;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::num::NonZeroU8;

#[derive(Deserialize)]
struct Controls {
    control: Vec<Control>,
}

#[derive(Deserialize)]
struct Control {
    id: String,
    delay: Option<u8>,
    feedback: Option<u8>,
    filter: Option<u16>,
    after_delay: Option<u8>,
    after_feedback: Option<u8>,
    after_filter: Option<u16>,
}

#[test]
fn echo_space_changes_the_filter_on_a_song_turn() {
    let vectors: Controls = toml::from_str(&vector_file::read("audio-transport").unwrap()).unwrap();
    let row = vectors
        .control
        .into_iter()
        .find(|row| row.id == "M-echo-space")
        .unwrap();
    let pitch = MusicalPitch::new(24).unwrap();
    let content = [TrackContent {
        phrases: Vec::from([Vec::from([
            MusicEvent::EchoSpace {
                delay: row.delay.unwrap(),
                feedback: row.feedback.unwrap(),
                filter: row.filter.unwrap(),
            },
            MusicEvent::Tone(pitch),
            MusicEvent::Complete,
        ])]),
    }];
    let song = starting_song(pitch);
    let mut admitted_song = (crate::Admission {
        timbres: 1,
        echo_delay: 2,
    })
    .song(song, &content)
    .unwrap();
    turn(&mut admitted_song);
    assert_eq!(Some(admitted_song.mix.echo_delay), row.after_delay);
    assert_eq!(Some(admitted_song.mix.feedback), row.after_feedback);
    assert_eq!(Some(admitted_song.mix.filter), row.after_filter);
}

fn starting_song(pitch: MusicalPitch) -> SongState {
    SongState {
        tracks: Vec::from([TrackState {
            position: TrackPosition::Root { cursor: 0 },
            note: MusicTurns(NonZeroU8::MIN),
            release: 1,
            duration: MusicTurns(NonZeroU8::new(8).unwrap()),
            articulation: 128,
            pitch,
            loudness: Loudness(2560),
            ramp: None,
            timbre: TimbreId(0),
            offset: PitchOffset::Zero,
            strength: 64,
        }]),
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
