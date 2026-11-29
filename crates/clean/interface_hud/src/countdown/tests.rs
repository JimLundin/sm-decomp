use super::{Beat, FinishedFrames, RHYTHM, hundredths_taken};

/// The spec's sums: each row takes 53 hundredths but the last, which takes 54; 213 in all.
#[test]
fn the_rhythm_takes_213_hundredths_over_128_frames() {
    let cells: Vec<u32> = RHYTHM.values().map(|&h| u32::from(h)).collect();
    assert_eq!(cells.len(), 128);
    let rows: Vec<u32> = cells.chunks(32).map(|row| row.iter().sum()).collect();
    assert_eq!(rows, [53, 53, 53, 54]);
    assert_eq!(cells.iter().sum::<u32>(), 213);
}

/// Every count of finished frames falls on a beat, its remainder mod 128, so the count's
/// wrap from 65,535 to 0 is a beat like any other.
#[test]
fn every_count_has_a_beat_and_its_hundredths() {
    for count in 0..=u16::MAX {
        let beat = Beat::of(FinishedFrames(count));
        assert_eq!(beat, Beat(usize::from(count % 128)));
        assert_eq!(
            hundredths_taken(FinishedFrames(count)),
            u32::from(RHYTHM[beat])
        );
    }
}
