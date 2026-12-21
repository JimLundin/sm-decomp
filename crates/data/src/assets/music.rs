use std::borrow::Cow;

use rooms::doors::RoomMusic;
use sound::{
    MusicBank, MusicBankRow, MusicHeard, MusicPlace, MusicSet, MusicTrack, MusicTrackSelection,
};

const SETS: [(MusicSet, u16); 24] = [
    (MusicSet::TITLE, 0x03),
    (set("empty_crateria"), 0x06),
    (set("lower_crateria"), 0x09),
    (set("upper_crateria"), 0x0c),
    (set("green_brinstar"), 0x0f),
    (set("red_brinstar"), 0x12),
    (set("upper_norfair"), 0x15),
    (set("lower_norfair"), 0x18),
    (set("maridia"), 0x1b),
    (set("tourian"), 0x1e),
    (set("mother_brain"), 0x21),
    (set("boss_fight_1"), 0x24),
    (set("boss_fight_2"), 0x27),
    (set("miniboss_fight"), 0x2a),
    (MusicSet::CERES, 0x2d),
    (set("wrecked_ship"), 0x30),
    (set("zebes_explosion"), 0x33),
    (MusicSet::INTRO_PAGES, 0x36),
    (set("death"), 0x39),
    (set("credits"), 0x3c),
    (MusicSet::OPENING_FIRST, 0x3f),
    (MusicSet::OPENING_SECOND, 0x42),
    (set("baby_metroid"), 0x45),
    (set("samus_theme"), 0x48),
];

const fn set(name: &'static str) -> MusicSet {
    MusicSet::new(Cow::Borrowed(name))
}

const SHARED: [(MusicTrack, u16); 4] = [
    (MusicTrack::new(Cow::Borrowed("fanfare")), 1),
    (MusicTrack::new(Cow::Borrowed("item_fanfare")), 2),
    (MusicTrack::new(Cow::Borrowed("elevator")), 3),
    (MusicTrack::new(Cow::Borrowed("before_the_statues")), 4),
];

const LOCAL: [(MusicSet, MusicTrack, u16); 9] = [
    (MusicSet::TITLE, MusicTrack::OPENING_THEME, 1),
    (MusicSet::TITLE, MusicTrack::TITLE_THEME, 2),
    (MusicSet::OPENING_FIRST, MusicTrack::CAPTIVITY, 1),
    (MusicSet::OPENING_SECOND, MusicTrack::GALAXY_AT_PEACE, 1),
    (MusicSet::INTRO_PAGES, MusicTrack::PAGES_THEME, 1),
    (MusicSet::CERES, MusicTrack::STATION_THEME, 1),
    (
        MusicSet::CERES,
        MusicTrack::new(Cow::Borrowed("arrival")),
        2,
    ),
    (MusicSet::CERES, MusicTrack::ESCAPE, 3),
    (
        MusicSet::CERES,
        MusicTrack::new(Cow::Borrowed("time_up")),
        4,
    ),
];

#[must_use]
pub fn bank() -> Option<MusicBank> {
    let mut rows: Vec<_> = SHARED
        .into_iter()
        .map(|(track, _)| MusicBankRow::Shared(track))
        .collect();
    for (set, track, place) in LOCAL {
        rows.push(MusicBankRow::Local {
            set,
            place: MusicPlace::new(place)?,
            track: Some(track),
        });
    }
    MusicBank::new(SETS.into_iter().map(|(set, _)| set).collect(), rows).ok()
}

#[must_use]
pub fn set_at(number: u16) -> Option<MusicSet> {
    SETS.into_iter()
        .find(|(_, id)| *id == number)
        .map(|(set, _)| set)
}

#[must_use]
pub fn set_number(set: &MusicSet) -> Option<u16> {
    SETS.iter().find(|(name, _)| name == set).map(|(_, id)| *id)
}

const LAST_SHARED: u16 = 4;
const LAST_TRACK: u16 = 0x7f;

#[must_use]
pub fn track_at(number: u16) -> Option<MusicHeard> {
    let selection = match number {
        0 => return Some(MusicHeard::Silence),
        1..=LAST_SHARED => {
            let (track, _) = SHARED.into_iter().find(|(_, id)| *id == number)?;
            MusicTrackSelection::Shared(track)
        }
        5..=LAST_TRACK => {
            MusicTrackSelection::Place(MusicPlace::new(number.checked_sub(LAST_SHARED)?)?)
        }
        _ => return None,
    };
    Some(MusicHeard::Track(selection))
}

#[must_use]
pub fn named_track_number(name: &MusicTrack) -> Option<u16> {
    if let Some((_, id)) = SHARED.iter().find(|(track, _)| track == name) {
        return Some(*id);
    }
    let (_, _, place) = LOCAL.into_iter().find(|(_, track, _)| track == name)?;
    place.checked_add(LAST_SHARED)
}

#[must_use]
pub fn track_number(selection: &MusicTrackSelection) -> Option<u16> {
    match selection {
        MusicTrackSelection::Shared(track) => SHARED
            .iter()
            .find(|(name, _)| name == track)
            .map(|(_, id)| *id),
        MusicTrackSelection::Place(place) => place
            .get()
            .checked_add(LAST_SHARED)
            .filter(|&id| id <= LAST_TRACK),
    }
}

#[must_use]
pub fn room_music(set: u8, track: u8) -> Option<RoomMusic> {
    let set = match set {
        0 => None,
        id => Some(set_at(u16::from(id))?),
    };
    let track = match track {
        0 => None,
        0x80 => Some(MusicHeard::Silence),
        id => Some(track_at(u16::from(id))?),
    };
    Some(RoomMusic { set, track })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_back(id: u16) -> Option<u16> {
        let MusicHeard::Track(track) = track_at(id)? else {
            return None;
        };
        track_number(&track)
    }

    #[test]
    fn native_music_round_trips_without_labels_for_local_places() {
        let bank = bank().unwrap();
        for (set, id) in SETS {
            assert_eq!(set_at(id).as_ref(), Some(&set));
            assert_eq!(set_number(&set), Some(id));
        }
        for (set, name, place) in LOCAL {
            let track = bank.resolve_track(&name).unwrap();
            assert_eq!(named_track_number(&name), track_number(&track));
            assert_eq!(track_number(&track), Some(place + LAST_SHARED));
            assert_eq!(bank.track_label(Some(&set), &track), Some(&name));
        }
        for id in 1..=LAST_TRACK {
            assert_eq!(read_back(id), Some(id));
        }
        assert_eq!(track_at(0x80), None);
        assert_eq!(
            track_number(&MusicTrackSelection::Place(MusicPlace::new(124).unwrap())),
            None
        );
        assert_eq!(
            track_number(&MusicTrackSelection::Place(
                MusicPlace::new(u16::MAX).unwrap()
            )),
            None
        );
        assert_eq!(room_music(0x2e, 0), None);
        assert_eq!(room_music(0, 0x81), None);
    }

    #[test]
    fn a_room_can_name_silence_or_inherit_each_music_field() {
        let silent = room_music(0, 0x80).unwrap();
        assert_eq!(silent.set, None);
        assert_eq!(silent.track, Some(MusicHeard::Silence));
        let inherited = room_music(0x2d, 0).unwrap();
        assert_eq!(inherited.set, Some(MusicSet::CERES));
        assert_eq!(inherited.track, None);
        let local = room_music(0x2d, 5).unwrap();
        assert_eq!(local.track, track_at(5));
    }
}
