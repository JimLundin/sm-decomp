use super::{data_failure, result::Outcome};
use crate::source::WramWord;
use data::assets::music::{BEFORE_THE_FIRST_PLACE, SETS, active_track_at, rows, set_at, track_at};
use sound::{MusicChange, MusicHeard, MusicReply, MusicRequest};

pub(crate) const READY_IN_SILENCE: MusicReply = MusicReply {
    waiting: sound::MusicWaiting::Ready,
    set: None,
    track: MusicHeard::Silence,
};

const SET_ENTRY: u16 = 0xff00;
const CURRENT_SET: usize = 0x07f3;
const CURRENT_TRACK: usize = 0x07f5;
const ROOM_SET: usize = 0x07cb;
const QUEUE_BYTES: u16 = 16;
const QUEUE_NEXT: WramWord = WramWord {
    name: "MUSIC_QUEUE_NEXT",
    offset: 0x0639,
};
const QUEUE_TRACKS: WramWord = WramWord {
    name: "MUSIC_TRACKS",
    offset: 0x0619,
};
const QUEUE_DELAYS: WramWord = WramWord {
    name: "MUSIC_DELAYS",
    offset: 0x0629,
};

pub(crate) fn entry(change: &MusicChange) -> Option<u16> {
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

pub(crate) fn words(request: &MusicRequest) -> Option<[u16; 2]> {
    Some([entry(&request.change)?, request.delay.passes().get()])
}

pub(crate) fn queued_since(previous: &[u8], current: &[u8]) -> Result<Vec<[u16; 2]>, Outcome> {
    let cursor = |wram| {
        let next = QUEUE_NEXT
            .read(wram)
            .map_err(|_| data_failure(None, QUEUE_NEXT.name))?;
        if next < QUEUE_BYTES && next.is_multiple_of(2) {
            Ok(next)
        } else {
            Err(data_failure(None, QUEUE_NEXT.name))
        }
    };
    let first = cursor(previous)?;
    let last = cursor(current)?;
    let mask = QUEUE_BYTES - 1;
    let bytes = last.wrapping_sub(first) & mask;
    (0..bytes)
        .step_by(2)
        .map(|distance| {
            let offset = first.wrapping_add(distance) & mask;
            let read = |table: WramWord| {
                WramWord {
                    name: table.name,
                    offset: table.offset.wrapping_add(offset),
                }
                .read(current)
                .map_err(|_| data_failure(None, table.name))
            };
            Ok([read(QUEUE_TRACKS)?, read(QUEUE_DELAYS)?])
        })
        .collect()
}

pub(crate) fn queued_room_changes(
    previous: &[u8],
    current: &[u8],
) -> Result<Vec<MusicChange>, Outcome> {
    let set = current
        .get(ROOM_SET)
        .ok_or_else(|| data_failure(None, "room music set"))?;
    let set = set_at(u16::from(*set));
    queued_since(previous, current)?
        .into_iter()
        .map(|[command, _]| match command {
            0xff01..=0xffff => set_at(command & 0xff)
                .map(MusicChange::Set)
                .ok_or_else(|| data_failure(None, "queued music set")),
            track => Ok(match track_at(set.as_ref(), track) {
                MusicHeard::Silence => MusicChange::Silence,
                MusicHeard::Track(track) => MusicChange::Track(track),
            }),
        })
        .collect()
}

pub(crate) fn reply(wram: &[u8]) -> Result<MusicReply, Outcome> {
    let set = set_at(word(wram, CURRENT_SET)?);
    let track = active_track_at(set.as_ref(), word(wram, CURRENT_TRACK)?);
    Ok(MusicReply {
        waiting: sound::MusicWaiting::Ready,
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

#[cfg(test)]
mod tests {
    use sound::{MusicChange, MusicHeard, MusicSet, MusicTrack};

    #[test]
    fn the_bank_reads_back_the_numbers_it_writes() {
        let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x07, 0]);
        let reply = super::reply(&wram).unwrap();
        assert!(!reply.waiting.is_waiting());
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
        let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x03, 0]);
        let reply = super::reply(&wram).unwrap();
        assert_eq!(
            reply.track,
            MusicHeard::Track(MusicTrack::new(std::borrow::Cow::Borrowed("elevator")))
        );
        wram.splice(0x07f5..0x07f7, [0x08, 0]);
        let reply = super::reply(&wram).unwrap();
        assert_eq!(
            reply.track,
            MusicHeard::Track(MusicTrack::new(std::borrow::Cow::Borrowed("time_up")))
        );
    }

    #[test]
    fn queued_room_changes_keep_write_order_across_the_ring() {
        let mut previous = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        previous[0x0639] = 14;
        let mut current = previous.clone();
        current[0x0639] = 6;
        current[0x0627..0x0629].copy_from_slice(&0_u16.to_le_bytes());
        current[0x0619..0x061b].copy_from_slice(&0xff2d_u16.to_le_bytes());
        current[0x061b..0x061d].copy_from_slice(&0x0007_u16.to_le_bytes());
        current[0x061d..0x061f].copy_from_slice(&0x0080_u16.to_le_bytes());
        current[0x07cb] = 0x2d;
        current[0x07f3] = 0x2e;
        assert_eq!(
            super::queued_room_changes(&previous, &current).unwrap(),
            [
                MusicChange::Silence,
                MusicChange::Set(MusicSet::CERES),
                MusicChange::Track(MusicTrack::ESCAPE),
                MusicChange::Silence,
            ],
        );
        assert_eq!(
            super::queued_room_changes(&current, &current).unwrap(),
            Vec::<MusicChange>::new(),
        );
    }

    #[test]
    fn the_active_track_keeps_an_unknown_number() {
        let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        wram[super::CURRENT_TRACK] = 0x80;
        let reply = super::reply(&wram).unwrap();
        assert_eq!(
            reply.track,
            MusicHeard::Track(MusicTrack::new(std::borrow::Cow::Borrowed("track 0x0080")))
        );
    }

    #[test]
    fn a_number_the_bank_does_not_name_keeps_its_number() {
        let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        wram.splice(0x07f3..0x07f7, [0x2e, 0, 0x09, 0]);
        let reply = super::reply(&wram).unwrap();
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
