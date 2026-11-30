//! Imports the opening Ceres arrangement and the cues admitted by resident audio.

mod effect;
mod music;
mod source;

use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, Rom, RomAddress};
use crate::room::{self, Music};
use data::assets::audio::{Content, ResidentAudio, ResidentMusicReply};
use data::assets::world::rooms::{
    CERES_ELEVATOR_ROOM, DEAD_SCIENTIST_ROOM, FALLING_TILE_ROOM, MAGNET_STAIRS_ROOM,
};
use data::id::RoomId;
use data::room::Area;

use source::{Resources, Upload};

const OPENING_ROUTE: [RoomId; 4] = [
    CERES_ELEVATOR_ROOM,
    FALLING_TILE_ROOM,
    MAGNET_STAIRS_ROOM,
    DEAD_SCIENTIST_ROOM,
];

/// Imports the resident arrangement for a room reached from the Ceres elevator in the opening
/// route. The elevator's initial state selects the song. Each subsequent room must retain it.
///
/// # Errors
///
/// Returns an error if the room or one of the required audio assets cannot be admitted.
pub fn resident_ceres(rom: &Rom, selected: RoomId) -> Result<ResidentAudio, Refused> {
    let image = rom.lorom();
    let selection = opening_selection(image, selected)?;
    decode(image, selection)
}

fn opening_selection(rom: Lorom<'_>, selected: RoomId) -> Result<Music, Refused> {
    let end = OPENING_ROUTE
        .iter()
        .position(|&candidate| candidate == selected)
        .ok_or_else(|| selection_fault(selected))?;
    let decode_room = |id| {
        let key = crate::world::key(id).ok_or_else(|| selection_fault(id))?;
        let decoded = room::decode(rom, key)?;
        if decoded.area != Area::Ceres {
            return Err(selection_fault(id));
        }
        Ok(decoded)
    };
    let entrance = decode_room(CERES_ELEVATOR_ROOM)?;
    let selection = entrance.default.music;
    if selection.data == 0 || selection.data % 3 != 0 || selection.track < 5 {
        return Err(selection_fault(CERES_ELEVATOR_ROOM));
    }
    for id in OPENING_ROUTE
        .into_iter()
        .take(end.saturating_add(1))
        .skip(1)
    {
        if decode_room(id)?
            .states()
            .any(|(_, state)| state.music != (Music { data: 0, track: 0 }))
        {
            return Err(selection_fault(id));
        }
    }
    Ok(selection)
}

fn selection_fault(id: RoomId) -> Refused {
    Refused::new(&format!("room {} opening music", id.0), Why::Unknown)
}

// The data selector is already a byte offset in the table of long pointers.
const MUSIC_UPLOADS: RomAddress = RomAddress::new(0x8f, 0xe7e1);

fn decode(rom: Lorom<'_>, selection: Music) -> Result<ResidentAudio, Refused> {
    let read = Reader::new(rom, "common audio upload");
    let common = Upload::read(read, MUSIC_UPLOADS)?;
    let read = read.record("Ceres audio upload");
    let song_pointer = read.advance(MUSIC_UPLOADS, usize::from(selection.data))?;
    let area = Upload::read(read, song_pointer)?;
    let mut resources = Resources::new(&common, &area);
    let (tracks, echo_delay) = music::decode(&area, selection.track, &mut resources)?;
    let (effects, aliases) = effect::decode(&common, &area, &mut resources)?;
    Ok(ResidentAudio {
        content: Content { tracks, effects },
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
