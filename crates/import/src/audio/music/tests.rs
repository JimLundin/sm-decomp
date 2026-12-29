use super::{
    Articulation, MusicEvent, MusicTurns, Refused, Resources, Upload, Why, arrangement_fault,
    decode, track_fault,
};
use crate::audio::tests::{UploadBlock, blocks};
use crate::rom::{TestPatch, patched_image};
use std::num::NonZeroU8;

fn import_song(bytes: &[u8]) -> Result<super::DecodedMusic, Refused> {
    let image = blocks(&[
        UploadBlock {
            destination: 0x5800,
            payload: Vec::from([200; 24]),
        },
        UploadBlock {
            destination: 0x5828,
            payload: bytes.to_vec(),
        },
    ]);
    let song = Upload::parse(&image).unwrap();
    let common = Upload::parse(&[0; 4]).unwrap();
    decode(&song, 5, &mut Resources::new(&common, &song))
}

fn check_refused_songs(track: &[u8], first_phrase: &[u8], second_phrase: &[u8]) {
    let malformed = patched_image(track, &[TestPatch::bytes(18, &0x6800_u16.to_le_bytes())]);
    assert_eq!(
        import_song(&malformed),
        Err(Refused::new("audio upload pointer", Why::Unknown))
    );

    let unsupported = patched_image(track, &[TestPatch::bytes(36, &[0xf1])]);
    assert_eq!(import_song(&unsupported), Err(track_fault()));

    let third_track = patched_image(track, &[TestPatch::bytes(20, &[0x40])]);
    assert_eq!(import_song(&third_track), Err(arrangement_fault()));

    let finite = patched_image(track, &[TestPatch::bytes(10, &[2])]);
    assert_eq!(import_song(&finite), Err(arrangement_fault()));

    let aliased = [
        0x582a_u16.to_le_bytes().as_slice(),
        &[0x32, 0x58, 0xff, 0, 0x2a, 0x58, 0, 0],
        &[0x42, 0x58, 0x48, 0x58],
        &[0; 12],
        first_phrase,
        second_phrase,
        &[0; 4],
    ]
    .concat();
    assert_eq!(
        import_song(&aliased),
        Err(Refused::new("audio upload pointer", Why::Unknown))
    );
}

#[test]
fn opening_song_refs_are_bounded_and_unsupported_controls_are_rejected() {
    let first_phrase = [0xf7, 2, 0, 0, 0x94, 0];
    let second_phrase = [4, 0x32, 0x96, 0];
    let segments = [
        0x5830_u16.to_le_bytes().as_slice(),
        &[0; 6],
        &[0x38, 0x58, 0xff, 0, 0x30, 0x58, 0, 0],
        &[0x48, 0x58, 0x4e, 0x58],
        &[0; 12],
        &first_phrase,
        &second_phrase,
        &[0; 4],
    ]
    .concat();
    let track: [u8; 46] = segments.try_into().expect("complete opening track");
    let decoded = import_song(&track).unwrap();
    assert_eq!(decoded.tracks.len(), 2);
    let second = decoded.tracks.last().expect("second opening track");
    assert_eq!(decoded.echo_delay, 2);
    let timing = second
        .phrases
        .first()
        .and_then(|phrase| phrase.first())
        .expect("the second track begins with timing");
    assert_eq!(
        timing,
        &MusicEvent::Timing {
            duration: MusicTurns(NonZeroU8::new(4).unwrap()),
            articulation: Some(Articulation {
                ratio: 200,
                strength: 200
            }),
        },
        "opening timing for the second track",
    );

    check_refused_songs(&track, &first_phrase, &second_phrase);
}
