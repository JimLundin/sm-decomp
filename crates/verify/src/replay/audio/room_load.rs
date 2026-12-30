use super::super::index::is_valid_hash;
use super::{AudioPacket, InputTape, NativeAudioArm, encode, is_alias_match};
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
#[serde(deny_unknown_fields)]
struct Groups<T> {
    action: T,
    ambient: T,
    contact: T,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Origin {
    schema: String,
    room: String,
    locked_seed_sha256: String,
    control_sha256: String,
    expiry_sha256: String,
    requests: [Request; 3],
    history: Groups<ReleaseHistory>,
    sender: Groups<SenderState>,
}

impl Origin {
    pub(crate) fn load(
        sources: &Sources,
        declaration: &AudioPacket,
        arm: NativeAudioArm,
        current_tape: &str,
    ) -> Result<Self, Outcome> {
        let packet: Self = declaration.origin.read(&sources.native)?;
        let lock = if sources.lock.as_os_str().is_empty() {
            const LSNES_LOCK_TEXT: &str = include_str!("../../../../../scenarios/locks/lsnes.toml");
            Lock::parse(LSNES_LOCK_TEXT).map_err(|_| data_failure(None, "record lock schema"))?
        } else {
            read_lock(sources)?
        };
        let locked = lock
            .row(&RowId(declaration.seed_row.clone()))
            .and_then(|row| row.seed_record);
        let seed_identity = Sha256::try_from(packet.locked_seed_sha256.as_str())
            .map_err(|_| data_failure(None, "opening Ceres locked seed identity"))?;
        let selected_tape = match arm {
            NativeAudioArm::Control => &packet.control_sha256,
            NativeAudioArm::Expiry => &packet.expiry_sha256,
        };
        if packet.schema != "opening-ceres-audio-v1"
            || packet.room != "magnet-stairs"
            || Some(seed_identity) != locked
            || !is_valid_hash(&packet.control_sha256)
            || !is_valid_hash(&packet.expiry_sha256)
            || packet.control_sha256 == packet.expiry_sha256
        {
            Err(data_failure(None, "opening Ceres audio origin lineage"))
        } else {
            Ok(())
        }?;
        if selected_tape == current_tape {
            Ok(packet)
        } else {
            Err(data_failure(None, "opening Ceres audio origin arm"))
        }
    }
}

fn by_group<T>(groups: Groups<T>) -> enum_map::EnumMap<SoundGroup, T> {
    enum_map::EnumMap::from_array([groups.action, groups.ambient, groups.contact])
}

pub(crate) struct Admitted {
    pub(crate) state: State,
    pub(crate) content: audio::Content,
    pub(crate) aliases: CueAliases,
}

fn is_native_graph(bank: &data::assets::audio::ResidentAudio, tape: &InputTape) -> bool {
    bank.content.tracks == tape.content.tracks
        && bank.content.effects == *tape.content.effects.by_cue()
        && bank.music_reply == tape.seed.resident_music_reply
        && bank.echo_delay == tape.seed.song.mix.echo_delay
        && is_alias_match(&bank.aliases, &tape.aliases)
        && tape.aliases.iter().all(|alias| is_routed(bank, alias))
}

fn is_routed(bank: &data::assets::audio::ResidentAudio, alias: &super::Alias) -> bool {
    matches!(
        (super::group(alias.group), bank.content.effect_bank.queue(alias.cue.id())),
        (Ok(observed), Ok(admitted)) if observed == admitted
    )
}

fn is_initial_reply(tape: &InputTape, line: SoundGroup) -> bool {
    encode(&tape.aliases, line, tape.seed.groups[line].reply)
        == tape.initial_replies.get(super::slot(line)).copied()
}

fn is_opening_load(
    tape: &InputTape,
    senders: &enum_map::EnumMap<SoundGroup, SenderState>,
    request_lines: enum_map::EnumMap<SoundGroup, Request>,
    history: &enum_map::EnumMap<SoundGroup, ReleaseHistory>,
) -> bool {
    let seed = &tape.seed;
    senders
        .values()
        .all(|sender| sender.progress == SenderProgress::Ready && sender.queue.cues().is_empty())
        && request_lines == seed.requests
        && !seed
            .groups
            .iter()
            .any(|(line, saved)| saved.history != history[line])
        && SoundGroup::IN_TURN_ORDER
            .into_iter()
            .all(|line| is_initial_reply(tape, line))
        && tape.initial_replies.first() == Some(&seed.resident_music_reply.original_byte)
}

fn ceres_bank(
    sources: &Sources,
    tape: &InputTape,
) -> Result<data::assets::audio::ResidentAudio, Outcome> {
    let image = std::fs::read(&sources.rom).map_err(|_| data_failure(None, "opening Ceres ROM"))?;
    let rom = import::rom::Rom::new(image)
        .map_err(|_| data_failure(None, "opening Ceres ROM identity"))?;
    let bank = crate::replay::cartridge::from_rom(&rom)?.sound;
    if is_native_graph(&bank, tape) {
        Ok(bank)
    } else {
        Err(data_failure(
            None,
            "ROM-selected audio and native graph disagree",
        ))
    }
}

pub(crate) fn admit(
    sources: &Sources,
    origin: Origin,
    tape: &InputTape,
) -> Result<Admitted, Outcome> {
    let bank = ceres_bank(sources, tape)?;
    let request_lines = enum_map::EnumMap::from_array(origin.requests);
    let history = by_group(origin.history);
    let senders = by_group(origin.sender);
    let seed = &tape.seed;
    if is_opening_load(tape, &senders, request_lines, &history) {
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
        Ok(Admitted {
            state,
            content,
            aliases,
        })
    } else {
        Err(data_failure(None, "opening Ceres audio load"))
    }
}
