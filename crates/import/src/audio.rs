mod effect;
mod music;
mod offers;
mod source;

use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, Rom, RomAddress};
use crate::room::{self, Music};
use data::assets::audio::{
    Content, CueAliases, CueId, EffectBank, EffectClip, ResidentAudio, ResidentMusicReply,
    TrackContent,
};
use data::assets::world::rooms::{
    CERES_ELEVATOR_ROOM, DEAD_SCIENTIST_ROOM, FALLING_TILE_ROOM, MAGNET_STAIRS_ROOM,
};
use data::room::Area;
use rooms::loader::RoomId;
use std::collections::BTreeMap;

use source::{Resources, Upload};

pub use offers::cue_for_native;
pub(crate) use offers::{block_offer, discovery_offers};

struct OpeningRoute {
    entrance: RoomId,
    continuation: [RoomId; 3],
}

const OPENING_ROUTE: OpeningRoute = OpeningRoute {
    entrance: CERES_ELEVATOR_ROOM,
    continuation: [FALLING_TILE_ROOM, MAGNET_STAIRS_ROOM, DEAD_SCIENTIST_ROOM],
};
const INHERIT_MUSIC: Music = Music { data: 0, track: 0 };

pub fn resident_ceres(rom: &Rom, selected: RoomId) -> Result<ResidentAudio, Refused> {
    let image = rom.lorom();
    let selection = opening_selection(image, selected)?;
    decode(image, selection)
}

pub fn effect_bank(rom: &Rom) -> Result<EffectBank, Refused> {
    offers::decode(rom.lorom())
}

fn opening_selection(rom: Lorom<'_>, selected: RoomId) -> Result<Music, Refused> {
    let OpeningRoute {
        entrance,
        continuation,
    } = OPENING_ROUTE;
    let rooms_to_check = core::iter::once(entrance)
        .chain(continuation)
        .position(|candidate| candidate == selected)
        .ok_or_else(|| selection_fault(selected))?;
    let decode_room = |id| {
        let key = crate::world::key(id).ok_or_else(|| selection_fault(id))?;
        let decoded = room::decode(rom, key)?;

        match decoded {
            ceres @ room::Room {
                area: Area::Ceres, ..
            } => Ok(ceres),
            _ => Err(selection_fault(id)),
        }
    };
    let selection = decode_room(entrance)?.default.music;
    if selection.data == 0 || selection.data % 3 != 0 || selection.track < 5 {
        Err(selection_fault(entrance))
    } else {
        Ok(())
    }?;
    for id in continuation.into_iter().take(rooms_to_check) {
        if decode_room(id)?
            .states()
            .into_iter()
            .any(|state| state.music != INHERIT_MUSIC)
        {
            Err(selection_fault(id))
        } else {
            Ok(())
        }?;
    }
    Ok(selection)
}

fn selection_fault(id: RoomId) -> Refused {
    Refused::new(&format!("room {} opening music", id.0), Why::Unknown)
}

const MUSIC_UPLOADS: RomAddress = RomAddress::new(0x8f, 0xe7e1);

#[derive(Debug, PartialEq, Eq)]
struct DecodedMusic {
    tracks: Vec<TrackContent>,
    echo_delay: u8,
}

#[derive(Debug, PartialEq, Eq)]
struct DecodedEffects {
    clips: BTreeMap<CueId, EffectClip>,
    aliases: CueAliases,
}

fn decode(rom: Lorom<'_>, selection: Music) -> Result<ResidentAudio, Refused> {
    let read = Reader::new(rom, "common audio upload");
    let common = Upload::read(read, MUSIC_UPLOADS)?;
    let upload_reader = read.record("Ceres audio upload");
    let song_pointer = upload_reader.advance(MUSIC_UPLOADS, usize::from(selection.data))?;
    let area = Upload::read(upload_reader, song_pointer)?;
    let mut resources = Resources::new(&common, &area);
    let DecodedMusic { tracks, echo_delay } =
        music::decode(&area, selection.track, &mut resources)?;
    let DecodedEffects {
        clips: effects,
        aliases,
    } = effect::decode(&common, &area, &mut resources)?;
    Ok(ResidentAudio {
        content: Content {
            effect_bank: offers::decode(rom)?,
            tracks,
            effects,
        },
        music_reply: ResidentMusicReply {
            identity: "resident-opening-forever".into(),
            original_byte: selection.track,
        },
        echo_delay,
        instruments: resources.instruments,
        samples: resources.samples,
        aliases,
    })
}

#[cfg(test)]
mod tests;
