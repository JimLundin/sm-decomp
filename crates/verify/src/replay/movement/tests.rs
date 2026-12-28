use super::roster_slots;
use crate::replay::result::Outcome;

fn capture(indices: &[u16]) -> Vec<u8> {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    for (offset, index) in indices.iter().enumerate() {
        let at = 0x17EC_usize.saturating_add(offset.saturating_mul(2));
        wram[at..at.saturating_add(2)].copy_from_slice(&index.to_le_bytes());
    }
    wram
}

#[test]
fn prior_roster_preserves_occurrences_and_stops_before_unrelated_words() {
    assert_eq!(
        roster_slots(&capture(&[192, 64, 192, u16::MAX, 5])).unwrap(),
        [3, 1, 3]
    );
    assert_eq!(
        roster_slots(&capture(&[u16::MAX])).unwrap(),
        Vec::<u16>::new()
    );
}

#[test]
fn malformed_or_unterminated_roster_is_a_data_failure() {
    let malformed_rosters = [
        Vec::from([63, u16::MAX]),
        Vec::from([2048, u16::MAX]),
        Vec::from([0; 33]),
    ];
    for indices in malformed_rosters {
        assert!(matches!(
            roster_slots(&capture(&indices)),
            Err(Outcome::DataFailure { .. })
        ));
    }
    assert!(matches!(
        roster_slots(&[]),
        Err(Outcome::DataFailure { .. })
    ));
}
