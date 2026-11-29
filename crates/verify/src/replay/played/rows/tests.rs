#[test]
fn a_run_reaches_the_rows_that_continue_it_and_counts_its_cuts_on_through_them() {
    use crate::lock::{Lock, RowId};
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scenarios/locks/lsnes.toml"
    );
    let lock = Lock::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let frames = |id: &str| lock.row(&RowId(id.into())).unwrap().frames.0;
    let first = frames("chain-any-0003-DFD7");
    let second = frames("chain-any-0004-E021");
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let mut chain = super::Chain::new(&lock, root, "chain-any-0003-DFD7").unwrap();
    assert_eq!(chain.place(0).unwrap(), (0, 0));
    assert_eq!(chain.place(first - 1).unwrap(), (0, first - 1));
    assert_eq!(
        chain.reached.len(),
        1,
        "a row is reached only when the run reaches it"
    );
    assert_eq!(chain.place(first).unwrap(), (1, 0));
    assert_eq!(chain.place(first + second + 2).unwrap(), (2, 2));
    let ids: Vec<_> = chain
        .reached
        .iter()
        .map(|(at, row)| (*at, row.id.0.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            (0, "chain-any-0003-DFD7"),
            (first, "chain-any-0004-E021"),
            (first + second, "chain-any-0005-E06B"),
        ]
    );
    assert!(
        chain.place(u64::MAX - 1).is_err(),
        "no row continues the capture's last"
    );
}

/// The new game's arrival ends one capture's seeds and Ceres's first room begins another's:
/// the room's seed is the movie frame after the arrival's last cut, so the run goes on into it.
#[test]
fn a_run_goes_on_into_the_row_of_another_capture_seeded_at_the_next_movie_frame() {
    use crate::lock::{Lock, RowId};
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scenarios/locks/lsnes.toml"
    );
    let lock = Lock::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let arrival = lock
        .row(&RowId("any-ceres-arrival".into()))
        .unwrap()
        .frames
        .0;
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let mut chain = super::Chain::new(&lock, root, "any-ceres-arrival").unwrap();
    assert_eq!(chain.place(arrival).unwrap(), (1, 0));
    assert_eq!(chain.reached[1].1.id.0, "chain-any-0001-DF45");
}
