#![cfg(test)]

use super::{ReplayContract, aliases_match, load};
use crate::lock::Sha256;
use crate::replay::index::{Index, Start};
use data::assets::audio::{ResidentAudio, SampleId};
use data::assets::world::rooms::{
    CERES_ELEVATOR_ROOM, DEAD_SCIENTIST_ROOM, MAGNET_STAIRS_ROOM, MORPH_BALL_ROOM,
};
use import::audio::resident_ceres;
use import::reader::{Refused, Why};
use import::rom::Rom;
use std::path::PathBuf;

fn resource_receipt(bank: &ResidentAudio) -> Sha256 {
    let mut bytes = Vec::new();
    for instrument in &bank.instruments {
        let SampleId(sample_id) = instrument.sample;
        let sample = bank.samples.get(usize::from(sample_id)).unwrap();
        bytes.extend(sample_id.to_le_bytes());
        let envelope = instrument.envelope;
        bytes.extend([envelope.attack_decay, envelope.sustain, envelope.gain]);
        bytes.extend(instrument.pitch_scale.to_le_bytes());
        bytes.extend(sample.frames.to_le_bytes());
        bytes.extend(sample.loop_from.unwrap_or(u32::MAX).to_le_bytes());
        bytes.extend(sample.source_sha256);
    }
    Sha256::of(&bytes)
}

#[test]
#[ignore = "requires the approved ROM and pinned native observations"]
fn opening_ceres_rom_content_matches_resident_observations() {
    let rom = PathBuf::from(std::env::var_os("SM_ROM").unwrap());
    let image = Rom::new(std::fs::read(rom).unwrap()).unwrap();
    let imported = resident_ceres(&image, MAGNET_STAIRS_ROOM).unwrap();
    for room in [CERES_ELEVATOR_ROOM, DEAD_SCIENTIST_ROOM] {
        assert!(
            resident_ceres(&image, room).unwrap() == imported,
            "carried room music"
        );
    }
    assert_eq!(
        resident_ceres(&image, MORPH_BALL_ROOM).err(),
        Some(Refused::new(
            &format!("room {} opening music", MORPH_BALL_ROOM.0),
            Why::Unknown
        ))
    );

    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "audio/native-control")
        .unwrap();
    let Start::NativeSeed { path, sha256 } = &case.start else {
        panic!("native control seed");
    };
    let native = PathBuf::from(std::env::var_os("SM_AUDIO_NATIVE").unwrap());
    let contract = case.audio_declaration().unwrap();
    let ReplayContract { packet, .. } = contract;
    let observed = load(&native.join(path), sha256, case.end.cut_inclusive, contract)
        .unwrap()
        .inputs;
    assert!(
        imported.content.tracks == observed.content.tracks,
        "song graph"
    );
    assert!(
        imported.content.effects == observed.content.effects,
        "cue graphs"
    );
    assert!(
        imported.music_reply == observed.seed.resident_music_reply,
        "music reply"
    );
    assert!(
        imported.echo_delay.eq(&observed.seed.song.mix.echo_delay),
        "the imported echo delay matches the resident song"
    );
    assert!(aliases_match(&imported.aliases, &observed.aliases));

    assert_eq!(imported.instruments.len(), packet.instruments);
    assert_eq!(imported.samples.len(), packet.samples);
    assert_eq!(
        resource_receipt(&imported),
        Sha256::try_from(packet.resources_sha256.as_str()).unwrap()
    );
}
