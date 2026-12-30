use std::borrow::Cow;

use rooms::doors::RoomMusic;
use sound::{
    MusicBank, MusicBankRow, MusicHeard, MusicPlace, MusicSet, MusicTrack, MusicTrackSelection,
};

struct SetNumber {
    set: MusicSet,
    number: u16,
}

impl SetNumber {
    const fn new(set: MusicSet, number: u16) -> Self {
        Self { set, number }
    }
}

const SETS: [SetNumber; 24] = [
    SetNumber::new(MusicSet::TITLE, 0x03),
    SetNumber::new(MusicSet::new(Cow::Borrowed("empty_crateria")), 0x06),
    SetNumber::new(MusicSet::new(Cow::Borrowed("lower_crateria")), 0x09),
    SetNumber::new(MusicSet::new(Cow::Borrowed("upper_crateria")), 0x0c),
    SetNumber::new(MusicSet::new(Cow::Borrowed("green_brinstar")), 0x0f),
    SetNumber::new(MusicSet::new(Cow::Borrowed("red_brinstar")), 0x12),
    SetNumber::new(MusicSet::new(Cow::Borrowed("upper_norfair")), 0x15),
    SetNumber::new(MusicSet::new(Cow::Borrowed("lower_norfair")), 0x18),
    SetNumber::new(MusicSet::new(Cow::Borrowed("maridia")), 0x1b),
    SetNumber::new(MusicSet::new(Cow::Borrowed("tourian")), 0x1e),
    SetNumber::new(MusicSet::new(Cow::Borrowed("mother_brain")), 0x21),
    SetNumber::new(MusicSet::new(Cow::Borrowed("boss_fight_1")), 0x24),
    SetNumber::new(MusicSet::new(Cow::Borrowed("boss_fight_2")), 0x27),
    SetNumber::new(MusicSet::new(Cow::Borrowed("miniboss_fight")), 0x2a),
    SetNumber::new(MusicSet::CERES, 0x2d),
    SetNumber::new(MusicSet::new(Cow::Borrowed("wrecked_ship")), 0x30),
    SetNumber::new(MusicSet::new(Cow::Borrowed("zebes_explosion")), 0x33),
    SetNumber::new(MusicSet::INTRO_PAGES, 0x36),
    SetNumber::new(MusicSet::new(Cow::Borrowed("death")), 0x39),
    SetNumber::new(MusicSet::new(Cow::Borrowed("credits")), 0x3c),
    SetNumber::new(MusicSet::OPENING_FIRST, 0x3f),
    SetNumber::new(MusicSet::OPENING_SECOND, 0x42),
    SetNumber::new(MusicSet::new(Cow::Borrowed("baby_metroid")), 0x45),
    SetNumber::new(MusicSet::new(Cow::Borrowed("samus_theme")), 0x48),
];

struct SharedTrack {
    track: MusicTrack,
    number: u16,
}

impl SharedTrack {
    const fn new(track: MusicTrack, number: u16) -> Self {
        Self { track, number }
    }
}

const SHARED: [SharedTrack; 4] = [
    SharedTrack::new(MusicTrack::new(Cow::Borrowed("fanfare")), 1),
    SharedTrack::new(MusicTrack::new(Cow::Borrowed("item_fanfare")), 2),
    SharedTrack::new(MusicTrack::new(Cow::Borrowed("elevator")), 3),
    SharedTrack::new(MusicTrack::new(Cow::Borrowed("before_the_statues")), 4),
];

struct LocalTrack {
    set: MusicSet,
    track: MusicTrack,
    place: u16,
}

impl LocalTrack {
    const fn new(set: MusicSet, track: MusicTrack, place: u16) -> Self {
        Self { set, track, place }
    }

    fn bank_row(self) -> Option<MusicBankRow> {
        Some(MusicBankRow::Local {
            set: self.set,
            place: MusicPlace::new(self.place)?,
            track: Some(self.track),
        })
    }
}

const LOCAL: [LocalTrack; 9] = [
    LocalTrack::new(MusicSet::TITLE, MusicTrack::OPENING_THEME, 1),
    LocalTrack::new(MusicSet::TITLE, MusicTrack::TITLE_THEME, 2),
    LocalTrack::new(MusicSet::OPENING_FIRST, MusicTrack::CAPTIVITY, 1),
    LocalTrack::new(MusicSet::OPENING_SECOND, MusicTrack::GALAXY_AT_PEACE, 1),
    LocalTrack::new(MusicSet::INTRO_PAGES, MusicTrack::PAGES_THEME, 1),
    LocalTrack::new(MusicSet::CERES, MusicTrack::STATION_THEME, 1),
    LocalTrack::new(
        MusicSet::CERES,
        MusicTrack::new(Cow::Borrowed("arrival")),
        2,
    ),
    LocalTrack::new(MusicSet::CERES, MusicTrack::ESCAPE, 3),
    LocalTrack::new(
        MusicSet::CERES,
        MusicTrack::new(Cow::Borrowed("time_up")),
        4,
    ),
];

#[must_use]
pub fn bank() -> Option<MusicBank> {
    let admitted: Option<Vec<MusicBankRow>> = SHARED
        .into_iter()
        .map(|row| Some(MusicBankRow::Shared(row.track)))
        .chain(LOCAL.into_iter().map(LocalTrack::bank_row))
        .collect();
    let rows = admitted?;
    MusicBank::new(SETS.into_iter().map(|row| row.set).collect(), rows).ok()
}

#[must_use]
pub fn set_at(number: u16) -> Option<MusicSet> {
    SETS.into_iter()
        .find(|row| row.number == number)
        .map(|row| row.set)
}

#[must_use]
pub fn set_number(set: &MusicSet) -> Option<u16> {
    SETS.iter()
        .find(|row| &row.set == set)
        .map(|row| row.number)
}

const LAST_SHARED: u16 = 4;
const LAST_TRACK: u16 = 0x7f;

#[must_use]
pub fn track_at(number: u16) -> Option<MusicHeard> {
    match number {
        0 => Some(MusicHeard::Silence),
        1..=LAST_SHARED => {
            let SharedTrack { track, .. } = SHARED.into_iter().find(|row| row.number == number)?;
            Some(MusicHeard::Track(MusicTrackSelection::Shared(track)))
        }
        5..=LAST_TRACK => {
            let place = MusicPlace::new(number.checked_sub(LAST_SHARED)?)?;
            Some(MusicHeard::Track(MusicTrackSelection::Place(place)))
        }
        _ => None,
    }
}

#[must_use]
pub fn named_track_number(name: &MusicTrack) -> Option<u16> {
    SHARED
        .iter()
        .find(|row| &row.track == name)
        .map(|row| row.number)
        .or_else(|| local_track_number(name))
}

fn local_track_number(name: &MusicTrack) -> Option<u16> {
    let LocalTrack { place, .. } = LOCAL.into_iter().find(|row| &row.track == name)?;
    place.checked_add(LAST_SHARED)
}

#[must_use]
pub fn track_number(selection: &MusicTrackSelection) -> Option<u16> {
    match selection {
        MusicTrackSelection::Shared(track) => SHARED
            .iter()
            .find(|row| &row.track == track)
            .map(|row| row.number),
        MusicTrackSelection::Place(place) => place
            .get()
            .checked_add(LAST_SHARED)
            .filter(|&id| id <= LAST_TRACK),
    }
}

#[must_use]
pub fn room_music(set: u8, track: u8) -> Option<RoomMusic> {
    let selected_set = match set {
        0 => None,
        id => Some(set_at(u16::from(id))?),
    };
    let selected_track = match track {
        0 => None,
        0x80 => Some(MusicHeard::Silence),
        id => Some(track_at(u16::from(id))?),
    };
    Some(RoomMusic {
        set: selected_set,
        track: selected_track,
    })
}

#[cfg(test)]
mod tests;
