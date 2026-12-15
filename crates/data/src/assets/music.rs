use std::borrow::Cow;

use rooms::doors::RoomMusic;
use sound::{MusicBankRow, MusicHeard, MusicPlace, MusicSet, MusicTrack};

pub const BEFORE_THE_FIRST_PLACE: u16 = 4;

pub const SETS: [(MusicSet, u8); 5] = [
    (MusicSet::TITLE, 0x03),
    (MusicSet::OPENING_FIRST, 0x3F),
    (MusicSet::OPENING_SECOND, 0x42),
    (MusicSet::INTRO_PAGES, 0x36),
    (MusicSet::CERES, 0x2D),
];

pub const SHARED_TRACKS: [(MusicTrack, u8); 3] = [
    (MusicTrack::new(Cow::Borrowed("fanfare")), 0x01),
    (MusicTrack::new(Cow::Borrowed("elevator")), 0x03),
    (MusicTrack::new(Cow::Borrowed("before_the_statues")), 0x04),
];

const ROWS: [(MusicSet, MusicTrack, u16); 8] = [
    (MusicSet::TITLE, MusicTrack::OPENING_THEME, 1),
    (MusicSet::TITLE, MusicTrack::TITLE_THEME, 2),
    (MusicSet::OPENING_FIRST, MusicTrack::CAPTIVITY, 1),
    (MusicSet::OPENING_SECOND, MusicTrack::GALAXY_AT_PEACE, 1),
    (MusicSet::INTRO_PAGES, MusicTrack::PAGES_THEME, 1),
    (MusicSet::CERES, MusicTrack::STATION_THEME, 1),
    (MusicSet::CERES, MusicTrack::ESCAPE, 3),
    (
        MusicSet::CERES,
        MusicTrack::new(Cow::Borrowed("time_up")),
        4,
    ),
];

#[must_use]
pub fn rows() -> Vec<MusicBankRow> {
    ROWS.into_iter()
        .filter_map(|(set, track, place)| {
            Some(MusicBankRow {
                set,
                track,
                place: MusicPlace::new(place)?,
            })
        })
        .collect()
}

#[must_use]
pub fn set_at(number: u16) -> Option<MusicSet> {
    (number != 0).then(|| {
        SETS.iter()
            .find(|&&(_, at)| u16::from(at) == number)
            .map_or_else(
                || MusicSet::new(unnamed("set", number)),
                |(set, _)| set.clone(),
            )
    })
}

#[must_use]
pub fn track_at(set: Option<&MusicSet>, number: u16) -> MusicHeard {
    let number = if number == 0x80 { 0 } else { number };
    active_track_at(set, number)
}

#[must_use]
pub fn active_track_at(set: Option<&MusicSet>, number: u16) -> MusicHeard {
    if number == 0 {
        return MusicHeard::Silence;
    }
    let track = SHARED_TRACKS
        .iter()
        .find(|&&(_, at)| u16::from(at) == number)
        .map(|(track, _)| track.clone())
        .or_else(|| {
            rows()
                .into_iter()
                .find(|row| {
                    Some(&row.set) == set
                        && BEFORE_THE_FIRST_PLACE.saturating_add(row.place.get()) == number
                })
                .map(|row| row.track)
        })
        .unwrap_or_else(|| MusicTrack::new(unnamed("track", number)));
    MusicHeard::Track(track)
}

#[must_use]
pub fn room_music(set: u8, track: u8) -> RoomMusic {
    let set = set_at(u16::from(set));
    let track = (track != 0).then(|| track_at(set.as_ref(), u16::from(track)));
    RoomMusic { set, track }
}

fn unnamed(kind: &str, number: u16) -> Cow<'static, str> {
    Cow::Owned(format!("{kind} {number:#06x}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_row_has_its_place() {
        assert_eq!(super::rows().len(), super::ROWS.len());
    }

    #[test]
    fn a_room_can_name_silence_or_inherit_each_music_field() {
        let silent = super::room_music(0, 0x80);
        assert_eq!(silent.set, None);
        assert_eq!(silent.track, Some(super::MusicHeard::Silence));

        let silent = super::room_music(0x2d, 0);
        assert_eq!(silent.set, Some(super::MusicSet::CERES));
        assert_eq!(silent.track, None);

        let named = super::room_music(0x2d, 0x05);
        assert_eq!(
            named.track,
            Some(super::MusicHeard::Track(super::MusicTrack::STATION_THEME))
        );
    }
}
