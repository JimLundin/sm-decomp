use std::borrow::Cow;

use sound::{MusicBankRow, MusicPlace, MusicSet, MusicTrack};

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

#[cfg(test)]
mod tests {
    #[test]
    fn every_row_has_its_place() {
        assert_eq!(super::rows().len(), super::ROWS.len());
    }
}
