use super::{AudioPacket, InputTape, aliases_match, encode};
use crate::lock::{Lock, RowId, Sha256};
use crate::replay::{Outcome, Sources, data_failure, read_lock};
use data::assets::audio::CueAliases;
use game::production::audio;
use serde::Deserialize;
use sound::{
    OfferCurrent, ReleaseHistory, Request, SenderCheckpoint, SenderProgress, SenderState,
    SoundGroup, State,
};

#[derive(Deserialize)]
struct Groups<T> {
    action: T,
    ambient: T,
    contact: T,
}

#[derive(Deserialize)]
struct Packet {
    schema: String,
    room: String,
    locked_seed_sha256: String,
    control_sha256: String,
    expiry_sha256: String,
    requests: [Request; 3],
    history: Groups<ReleaseHistory>,
    sender: Groups<SenderState>,
}

impl Packet {
    fn load(
        sources: &Sources,
        declaration: &AudioPacket,
        current_tape: &str,
    ) -> Result<Self, Outcome> {
        let packet: Self = declaration.origin.read(&sources.native)?;
        let lock = if sources.lock.as_os_str().is_empty() {
            Lock::parse(include_str!("../../../../../scenarios/locks/lsnes.toml"))
                .map_err(|_| data_failure(None, "record lock schema"))?
        } else {
            read_lock(sources)?
        };
        let locked = lock
            .row(&RowId(declaration.seed_row.clone()))
            .and_then(|row| row.seed_record);
        let seed_identity = Sha256::try_from(packet.locked_seed_sha256.as_str())
            .map_err(|_| data_failure(None, "opening Ceres locked seed identity"))?;
        if packet.schema != "opening-ceres-audio-v1"
            || packet.room != "magnet-stairs"
            || Some(seed_identity) != locked
            || (packet.control_sha256 != current_tape && packet.expiry_sha256 != current_tape)
        {
            return Err(data_failure(None, "opening Ceres audio origin lineage"));
        }
        Ok(packet)
    }
}

fn by_group<T>(groups: Groups<T>) -> enum_map::EnumMap<SoundGroup, T> {
    enum_map::EnumMap::from_array([groups.action, groups.ambient, groups.contact])
}

pub(crate) fn admit(
    sources: &Sources,
    declaration: &AudioPacket,
    tape: &InputTape,
    tape_hash: &str,
) -> Result<(State, audio::Content, CueAliases), Outcome> {
    let image = std::fs::read(&sources.rom).map_err(|_| data_failure(None, "opening Ceres ROM"))?;
    let rom = import::rom::Rom::new(image)
        .map_err(|_| data_failure(None, "opening Ceres ROM identity"))?;
    let bank = crate::replay::cartridge::from_rom(&rom)?.sound;
    let aliases_match = aliases_match(&bank.aliases, &tape.aliases);
    let routing_matches = tape.aliases.iter().all(|alias| {
        matches!(
            (super::group(alias.group), bank.content.effect_bank.queue(alias.cue)),
            (Ok(observed), Ok(admitted)) if observed == admitted
        )
    });
    let graph_matches =
        bank.content.tracks == tape.content.tracks && bank.content.effects == tape.content.effects;
    let music_matches = bank.music_reply == tape.seed.resident_music_reply
        && bank.echo_delay == tape.seed.song.mix.echo_delay;
    if !(graph_matches && music_matches && aliases_match && routing_matches) {
        return Err(data_failure(
            None,
            "ROM-selected audio and native graph disagree",
        ));
    }
    let packet = Packet::load(sources, declaration, tape_hash)?;
    let request_lines = enum_map::EnumMap::from_array(packet.requests);
    let history = by_group(packet.history);
    let senders = by_group(packet.sender);
    let seed = &tape.seed;
    let loaded = senders
        .values()
        .all(|sender| sender.progress == SenderProgress::Ready && sender.queue.cues().is_empty());
    let replies_match = SoundGroup::IN_TURN_ORDER.iter().all(|line| {
        encode(&tape.aliases, *line, seed.groups[*line].reply)
            == tape.initial_replies.get(super::slot(*line)).copied()
    });
    if !loaded
        || request_lines != seed.requests
        || seed
            .groups
            .iter()
            .any(|(line, saved)| saved.history != history[line])
        || !replies_match
        || tape.initial_replies.first() != Some(&seed.resident_music_reply.original_byte)
    {
        return Err(data_failure(None, "opening Ceres audio load"));
    }
    let state = State {
        sender: SenderCheckpoint {
            senders,
            request_lines,
            current: OfferCurrent::ENABLED,
        },
        groups: seed.groups.clone(),
        song: seed.song.clone(),
        music_reply: seed.resident_music_reply.clone(),
        resident_music_reply: seed.resident_music_reply.clone(),
        reservations: seed.reservations.clone(),
    };
    let aliases = bank.aliases.clone();
    let content = audio::Content::resident(bank)
        .map_err(|_| data_failure(None, "resident audio bank admission"))?;
    Ok((state, content, aliases))
}
