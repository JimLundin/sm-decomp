use super::*;

/// A wait of up to 5 frames that runs out at 0.
type OutAtNought = Frames<5>;

/// A wait of up to 5 frames that runs out at 1.
type OutAtOne = Frames<5, 1>;

#[test]
fn new_holds_min_to_max() {
    assert_eq!(OutAtNought::new(0), Some(OutAtNought::OUT));
    assert_eq!(OutAtNought::new(5), Some(OutAtNought::FULL));
    assert_eq!(OutAtNought::new(6), None);
    assert_eq!(OutAtOne::new(0), None);
    assert_eq!(OutAtOne::new(1), Some(OutAtOne::OUT));
    assert_eq!(OutAtOne::new(5), Some(OutAtOne::FULL));
    assert_eq!(OutAtOne::new(6), None);
    assert_eq!(OutAtNought::FULL.get(), 5);
    assert_eq!(OutAtOne::OUT.get(), 1);
}

#[test]
fn a_wait_with_min_0_runs_out_at_0() {
    assert_eq!(OutAtNought::FULL.counted_down(), OutAtNought::new(4));
    assert_eq!(
        OutAtNought::new(1).unwrap().counted_down(),
        Some(OutAtNought::OUT)
    );
    assert_eq!(OutAtNought::OUT.counted_down(), None);
    assert_eq!(OutAtNought::FULL.spent(), OutAtNought::new(4).unwrap());
    assert_eq!(OutAtNought::OUT.spent(), OutAtNought::OUT);
    assert!(OutAtNought::OUT.is_out());
    assert!(!OutAtNought::new(1).unwrap().is_out());
    assert!(!OutAtNought::FULL.is_out());
}

#[test]
fn a_wait_with_min_1_runs_out_at_1_and_is_never_0() {
    assert_eq!(OutAtOne::FULL.counted_down(), OutAtOne::new(4));
    assert_eq!(
        OutAtOne::new(2).unwrap().counted_down(),
        Some(OutAtOne::OUT)
    );
    assert_eq!(OutAtOne::OUT.counted_down(), None);
    assert_eq!(OutAtOne::OUT.spent(), OutAtOne::OUT);
    assert_eq!(OutAtOne::OUT.spent().get(), 1);
    assert!(OutAtOne::OUT.is_out());
    assert!(!OutAtOne::new(2).unwrap().is_out());
}

#[test]
fn waits_compare_by_frames_left() {
    assert!(OutAtNought::OUT < OutAtNought::FULL);
}

#[test]
fn try_from_takes_min_to_max_and_refuses_a_count_past_them() {
    let refused = Err("a wait's frames are outside its bounds");
    assert_eq!(OutAtNought::try_from(0), Ok(OutAtNought::OUT));
    assert_eq!(OutAtNought::try_from(5), Ok(OutAtNought::FULL));
    assert_eq!(OutAtNought::try_from(6).map(Frames::get), refused);
    assert_eq!(OutAtOne::try_from(0).map(Frames::get), refused);
    assert_eq!(OutAtOne::try_from(1), Ok(OutAtOne::OUT));
    assert_eq!(OutAtOne::try_from(5), Ok(OutAtOne::FULL));
    assert_eq!(OutAtOne::try_from(6).map(Frames::get), refused);
}
