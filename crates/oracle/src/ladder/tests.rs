use super::*;

#[test]
fn nearest_is_the_latest_rung_at_or_before() {
    let ladder = Ladder {
        directory: PathBuf::new(),
        rungs: [(10, String::new()), (20, String::new())].into(),
    };
    assert_eq!(ladder.nearest(9), None);
    assert_eq!(ladder.nearest(10), Some(10));
    assert_eq!(ladder.nearest(25), Some(20));
}

#[test]
fn differences_include_streams_of_the_same_length() {
    let mut first = vec![0; PLAIN_END];
    first.extend_from_slice(b"OHS2P");
    first.extend_from_slice(&[0; 146]);
    let mut second = first.clone();
    second[PLAIN_END + 5] = 1;
    assert_eq!(differences(&first, &second), [("streams", 1)]);
}
