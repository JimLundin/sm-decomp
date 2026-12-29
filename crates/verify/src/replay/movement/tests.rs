use super::roster_slots;
use crate::replay::result::Outcome;

fn capture(indices: &[u16]) -> Vec<u8> {
    const ROSTER: usize = 0x17EC;
    let roster = indices.iter().flat_map(|index| index.to_le_bytes());
    let after = 0x20000_usize
        .saturating_sub(ROSTER)
        .saturating_sub(indices.len().saturating_mul(2));
    std::iter::repeat_n(0, ROSTER)
        .chain(roster)
        .chain(std::iter::repeat_n(0, after))
        .collect()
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
        assert_eq!(
            roster_slots(&capture(&indices)),
            Err(Outcome::DataFailure {
                cut: None,
                source: "prior-cut interactive roster slot or termination".to_owned(),
            })
        );
    }
    assert_eq!(
        roster_slots(&[]),
        Err(Outcome::DataFailure {
            cut: None,
            source: "prior-cut interactive roster observation".to_owned(),
        })
    );
}
