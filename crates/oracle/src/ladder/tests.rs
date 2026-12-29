use super::*;

#[test]
fn nearest_is_the_latest_rung_at_or_before() {
    let ladder = Ladder {
        directory: PathBuf::new(),
        rungs: [10, 20]
            .into_iter()
            .map(|frame| (frame, String::new()))
            .collect(),
    };
    assert_eq!(ladder.nearest(9), None);
    assert_eq!(ladder.nearest(10), Some(10));
    assert_eq!(ladder.nearest(25), Some(20));
}

#[test]
fn differences_include_streams_of_the_same_length() {
    let first: Vec<u8> = std::iter::repeat_n(0, PLAIN_END)
        .chain(b"OHS2P".iter().copied())
        .chain(std::iter::repeat_n(0, 146))
        .collect();
    let second = crate::with_byte(&first, PLAIN_END + 5, 1).expect("a stream byte");
    assert_eq!(
        differences(&first, &second),
        [PartDifference {
            part: "streams".to_owned(),
            bytes: 1
        }]
    );
}
