use super::{data_failure, result::Outcome};
use data::assets::music::{SETS, SHARED_TRACKS, rows};
use sound::{MusicChange, MusicHeard, MusicReply, MusicRequest, MusicSet, MusicTrack};
use std::borrow::Cow;

pub(super) const READY_IN_SILENCE: MusicReply = MusicReply {
    waiting: false,
    set: None,
    track: MusicHeard::Silence,
};

const SET_ENTRY: u16 = 0xff00;
const BEFORE_THE_FIRST_PLACE: u16 = 4;
const CURRENT_SET: usize = 0x07f3;
const CURRENT_TRACK: usize = 0x07f5;

pub(super) fn entry(change: &MusicChange) -> Option<u16> {
    match change {
        MusicChange::Silence => Some(0),
        MusicChange::Set(set) => SETS
            .iter()
            .find(|(named, _)| named == set)
            .map(|&(_, number)| SET_ENTRY | u16::from(number)),
        MusicChange::Track(track) => rows()
            .into_iter()
            .find(|row| &row.track == track)
            .map(|row| BEFORE_THE_FIRST_PLACE.saturating_add(row.place.get())),
    }
}

pub(super) fn words(request: &MusicRequest) -> Option<[u16; 2]> {
    Some([entry(&request.change)?, request.delay.passes().get()])
}

pub(super) fn reply(waiting: bool, wram: &[u8]) -> Result<MusicReply, Outcome> {
    let set = match word(wram, CURRENT_SET)? {
        0 => None,
        number => Some(
            SETS.iter()
                .find(|&&(_, named)| u16::from(named) == number)
                .map_or_else(
                    || MusicSet::new(unnamed("set", number)),
                    |(set, _)| set.clone(),
                ),
        ),
    };
    let track = match word(wram, CURRENT_TRACK)? {
        0 => MusicHeard::Silence,
        number => MusicHeard::Track(
            SHARED_TRACKS
                .iter()
                .find(|&&(_, shared)| u16::from(shared) == number)
                .map(|(track, _)| track.clone())
                .or_else(|| {
                    rows()
                        .into_iter()
                        .find(|row| {
                            Some(&row.set) == set.as_ref()
                                && BEFORE_THE_FIRST_PLACE.saturating_add(row.place.get()) == number
                        })
                        .map(|row| row.track)
                })
                .unwrap_or_else(|| MusicTrack::new(unnamed("track", number))),
        ),
    };
    Ok(MusicReply {
        waiting,
        set,
        track,
    })
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    wram.get(at..at.saturating_add(2))
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, "current music"))
}

fn unnamed(kind: &str, number: u16) -> Cow<'static, str> {
    Cow::Owned(format!("{kind} {number:#06x}"))
}

#[cfg(test)]
mod tests {
    use sound::{MusicChange, MusicHeard, MusicSet, MusicTrack};

    #[test]
    fn the_bank_reads_back_the_numbers_it_writes() {
        let mut wram = vec![0_u8; 0x0800];
        wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x07, 0]);
        let reply = super::reply(true, &wram).unwrap();
        assert!(reply.waiting);
        assert_eq!(reply.set, Some(MusicSet::CERES));
        assert_eq!(reply.track, MusicHeard::Track(MusicTrack::ESCAPE));
        assert_eq!(
            super::entry(&MusicChange::Track(MusicTrack::ESCAPE)),
            Some(0x0007)
        );
        assert_eq!(
            super::entry(&MusicChange::Set(MusicSet::CERES)),
            Some(0xff2d)
        );
        assert_eq!(super::entry(&MusicChange::Silence), Some(0));
    }

    #[test]
    fn a_shared_track_is_named_in_any_set() {
        let mut wram = vec![0_u8; 0x0800];
        wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x03, 0]);
        let reply = super::reply(false, &wram).unwrap();
        assert_eq!(
            reply.track,
            MusicHeard::Track(MusicTrack::new(std::borrow::Cow::Borrowed("elevator")))
        );
        wram.splice(0x07f5..0x07f7, [0x08, 0]);
        let reply = super::reply(false, &wram).unwrap();
        assert_eq!(
            reply.track,
            MusicHeard::Track(MusicTrack::new(std::borrow::Cow::Borrowed("time_up")))
        );
    }

    #[test]
    fn a_number_the_bank_does_not_name_keeps_its_number() {
        let mut wram = vec![0_u8; 0x0800];
        wram.splice(0x07f3..0x07f7, [0x2e, 0, 0x09, 0]);
        let reply = super::reply(false, &wram).unwrap();
        assert_eq!(
            reply.set,
            Some(MusicSet::new(std::borrow::Cow::Borrowed("set 0x002e")))
        );
        assert_eq!(
            reply.track,
            MusicHeard::Track(MusicTrack::new(std::borrow::Cow::Borrowed("track 0x0009")))
        );
    }
}
