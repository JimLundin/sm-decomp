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
