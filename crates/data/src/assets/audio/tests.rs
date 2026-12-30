use super::{
    BTreeMap, Content, CueAlias, CueAliases, CueId, EffectBank, ResidentAudio, ResidentMusicReply,
    SoundGroup, cue_name,
};

#[test]
fn cue_alias_keys_encode_as_registry_names() {
    let alias = CueAlias {
        group: SoundGroup::Contact,
        byte: 1,
    };
    let aliases = cue_aliases(Vec::from([AliasRow {
        name: cue_name(CueId::Land).to_owned(),
        alias,
    }]));
    let decoded = canonical::from_bytes::<BTreeMap<String, CueAlias>>(
        &canonical::try_to_bytes(&aliases).unwrap(),
    );
    assert_eq!(
        decoded.unwrap(),
        BTreeMap::from([("Land".to_owned(), alias)])
    );
}

const fn contact_alias(byte: u8) -> CueAlias {
    CueAlias {
        group: SoundGroup::Contact,
        byte,
    }
}

fn land_audio() -> ResidentAudio {
    ResidentAudio {
        content: Content {
            effect_bank: EffectBank::new(&[]).unwrap(),
            effects: BTreeMap::new(),
            tracks: Vec::new(),
        },
        music_reply: ResidentMusicReply {
            identity: String::new(),
            original_byte: 0,
        },
        echo_delay: 0,
        instruments: Vec::new(),
        samples: Vec::new(),
        aliases: cue_aliases(Vec::from([land_row(1)])),
    }
}

#[derive(serde::Serialize)]
struct AliasRow {
    name: String,
    alias: CueAlias,
}

fn cue_aliases(rows: Vec<AliasRow>) -> CueAliases {
    rows.into_iter().map(|row| (row.name, row.alias)).collect()
}

fn land_row(byte: u8) -> AliasRow {
    AliasRow {
        name: "Land".to_owned(),
        alias: contact_alias(byte),
    }
}

#[derive(serde::Serialize)]
struct AudioWire {
    content: Content,
    music_reply: ResidentMusicReply,
    echo_delay: u8,
    instruments: Vec<super::Instrument>,
    samples: Vec<super::SampleSource>,
    aliases: Vec<AliasRow>,
}

fn wire(audio: &ResidentAudio, aliases: Vec<AliasRow>) -> canonical::CheckpointBytes {
    canonical::try_to_bytes(&AudioWire {
        content: audio.content.clone(),
        music_reply: audio.music_reply.clone(),
        echo_delay: audio.echo_delay,
        instruments: audio.instruments.clone(),
        samples: audio.samples.clone(),
        aliases,
    })
    .unwrap()
}

#[test]
fn resident_audio_refuses_identical_and_conflicting_alias_declarations() {
    let audio = land_audio();
    let single = wire(&audio, Vec::from([land_row(1)]));
    assert_eq!(canonical::try_to_bytes(&audio).unwrap(), single);
    assert_eq!(
        canonical::from_bytes::<ResidentAudio>(&single).as_ref(),
        Ok(&audio)
    );
    for [first, second] in [[1, 1], [1, 2], [2, 1]] {
        let repeated = wire(&audio, Vec::from([land_row(first), land_row(second)]));
        assert_eq!(
            canonical::from_bytes::<ResidentAudio>(&repeated),
            Err(canonical::DecodeError::Refused)
        );
    }
}
