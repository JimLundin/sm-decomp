#![cfg(test)]

fn test_lock_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/locks/lsnes.toml")
}

#[test]
fn a_run_reaches_the_rows_that_continue_it_and_counts_its_cuts_on_through_them() {
    use crate::lock::{Lock, RowId};
    let lock = Lock::parse(&std::fs::read_to_string(test_lock_path()).unwrap()).unwrap();
    let frames = |id: &str| lock.row(&RowId(id.into())).unwrap().frames.count();
    let first = frames("chain-any-0003-DFD7");
    let second = frames("chain-any-0004-E021");
    let repository = super::super::test_repository_root();
    let mut chain = super::Chain::new(&lock, &repository, "chain-any-0003-DFD7").unwrap();
    assert_eq!(
        chain.place(0).unwrap(),
        super::RowPosition { index: 0, local: 0 }
    );
    assert_eq!(
        chain.place(first - 1).unwrap(),
        super::RowPosition {
            index: 0,
            local: first - 1
        }
    );
    assert_eq!(
        chain.reached.len(),
        1,
        "a row is reached only when the run reaches it"
    );
    assert_eq!(
        chain.place(first).unwrap(),
        super::RowPosition { index: 1, local: 0 }
    );
    assert_eq!(
        chain.place(first + second + 2).unwrap(),
        super::RowPosition { index: 2, local: 2 }
    );
    assert_eq!(chain.reached.len(), 3, "reached row count");
    check_reached_rows(&chain, first, second);
    assert_eq!(
        chain.place(u64::MAX - 1).ok(),
        None,
        "no row continues the capture's last"
    );
}

fn check_reached_rows(chain: &super::Chain, first: u64, second: u64) {
    let [opening, continuation, following]: &[super::ReachedRow; 3] =
        chain.reached.as_slice().try_into().unwrap();
    assert_eq!(opening.first, 0);
    assert_eq!(
        chain.locked(opening).unwrap().id.as_str(),
        "chain-any-0003-DFD7"
    );
    assert_eq!(continuation.first, first);
    assert_eq!(
        chain.locked(continuation).unwrap().id.as_str(),
        "chain-any-0004-E021"
    );
    assert_eq!(following.first, first.strict_add(second));
    assert_eq!(
        chain.locked(following).unwrap().id.as_str(),
        "chain-any-0005-E06B"
    );
}

#[test]
fn a_run_goes_on_into_the_row_of_another_capture_seeded_at_the_next_movie_frame() {
    use crate::lock::{Lock, RowId};
    let path = test_lock_path();
    let lock = Lock::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let arrival = lock
        .row(&RowId("any-ceres-arrival".into()))
        .unwrap()
        .frames
        .count();
    let repository = super::super::test_repository_root();
    let root = repository.as_path();
    let mut chain = super::Chain::new(&lock, root, "any-ceres-arrival").unwrap();
    assert_eq!(
        chain.place(arrival).unwrap(),
        super::RowPosition { index: 1, local: 0 }
    );
    assert_eq!(
        chain
            .locked(chain.reached.get(1).expect("the second reached row"))
            .unwrap()
            .id
            .0,
        "chain-any-0001-DF45"
    );
}

const BAD_RECORD: &[u8] = b"FAIL";

fn recording(root: &std::path::Path, row: &crate::lock::Row, bytes: &[u8]) {
    use crate::cache::{Header, Recorder};
    use crate::lock::{Frame, RowId, Sha256};

    let RowId(id) = &row.id;
    let directory = root.join(id);
    std::fs::create_dir(&directory).unwrap();
    let header = Header {
        row: row.id.clone(),
        seed_record: row.seed_record,
        seed_words: row.seed_words,
        pads: row.pads,
        frames: row.frames,
        recorder: Recorder {
            lsnes: Sha256::of(b"recorder"),
            server: Sha256::of(b"server"),
        },
    };
    let entries: String = (0..row.frames.count())
        .flat_map(|number| [bad_entry(Frame(number)).to_string(), String::from("\n")])
        .collect();
    let index = format!("{header}{entries}");
    std::fs::write(directory.join("lean.txt"), index).unwrap();
    std::fs::write(directory.join("lean.bin"), bytes).unwrap();
}

fn bad_entry(frame: crate::lock::Frame) -> crate::cache::Entry {
    let crate::lock::Frame(number) = frame;
    let length = BAD_RECORD.len();
    crate::cache::Entry {
        frame,
        offset: usize::try_from(number)
            .unwrap()
            .checked_mul(length)
            .unwrap(),
        length,
        cut: crate::cache::CutKind::Requested,
    }
}

#[test]
fn a_broken_continuation_reports_the_run_cut_instead_of_the_local_frame() {
    use super::Rows;
    use crate::cache::Cache;
    use crate::lock::{Lock, RowId};
    use crate::replay::readers::record;

    let repository = super::super::test_repository_root();
    let root = repository.as_path();
    let text = std::fs::read_to_string(root.join("scenarios/locks/lsnes.toml")).unwrap();
    let lock = Lock::parse(&text).unwrap();
    let opening = lock.row(&RowId("any-power-on".into())).unwrap();
    let following = lock.row(&RowId("any-intro-0568".into())).unwrap();
    let cache = std::env::temp_dir().join(format!("played-continuation-{}", std::process::id()));
    std::fs::create_dir(&cache).unwrap();
    let mut rows = Rows::open(&lock, root, &cache, opening.id.as_str()).unwrap();
    let join = opening.frames.count();
    let local_request = 2;
    let request = join.checked_add(local_request).unwrap();
    recording(&cache, opening, &[]);
    let missing_cache = Cache::open(&cache, following);
    let missing = rows.record(request);
    recording(&cache, following, BAD_RECORD);
    let sought = rows.record(request);
    let at_join = rows.record(join);
    let indexed =
        Cache::open(&cache, following).map(|mut opened| record(&mut opened, local_request));
    drop(rows);
    let missing_error = missing_cache.unwrap_err();
    std::fs::remove_dir_all(cache).unwrap();

    check_missing_continuation(&missing_error, missing, join);
    check_bad_continuation([sought, at_join], indexed, join);
}

fn check_missing_continuation(
    missing_error: &crate::cache::CacheError,
    missing: Result<oracle_record::FrameRecord, super::Outcome>,
    join: u64,
) {
    use crate::cache::CacheError;
    let missing_kind = match missing_error {
        CacheError::Io { error, .. } => Some(error.kind()),
        CacheError::Read { .. }
        | CacheError::OlderFormat(_)
        | CacheError::Malformed { .. }
        | CacheError::WrongRow(_)
        | CacheError::Stale(_)
        | CacheError::OutOfRange(_)
        | CacheError::Record { .. }
        | CacheError::Mismatch(_) => None,
    };
    assert_eq!(missing_kind, Some(std::io::ErrorKind::NotFound));
    assert_eq!(
        missing.unwrap_err(),
        super::Outcome::DataFailure {
            cut: Some(join),
            source: missing_error.to_string(),
        }
    );
}

fn check_bad_continuation(
    failures: [Result<oracle_record::FrameRecord, super::Outcome>; 2],
    indexed: Result<Result<oracle_record::FrameRecord, super::Outcome>, crate::cache::CacheError>,
    join: u64,
) {
    use super::Outcome;
    let source = crate::cache::CacheError::Record {
        frame: crate::lock::Frame(0),
        error: oracle_record::codec::CodecError::BadMagic,
    }
    .to_string();
    for failure in failures {
        assert_eq!(
            failure.unwrap_err(),
            Outcome::DataFailure {
                cut: Some(join),
                source: source.clone(),
            }
        );
    }
    assert_eq!(
        indexed.unwrap().unwrap_err(),
        Outcome::DataFailure {
            cut: Some(0),
            source,
        }
    );
}

#[test]
#[ignore = "pinned record cache"]
fn projection_failures_after_a_join_use_the_run_cut() {
    use crate::lock::RowId;
    use crate::replay::{data_failure, read_lock, zebes};

    let sources = super::super::tests::sources();
    let lock = read_lock(&sources).unwrap();
    let opening = "chain-any-0003-DFD7";
    let join = lock.row(&RowId(opening.into())).unwrap().frames.count();
    let mut rows = super::super::open_rows(&sources, &lock, opening).unwrap();
    assert_eq!(
        rows.place(join).unwrap(),
        crate::replay::played::rows::RowLocation::new("chain-any-0004-E021".into(), 0)
    );
    let record = oracle_record::FrameRecord {
        wram: Vec::new(),
        ..rows.record(join).unwrap()
    };
    assert_eq!(
        zebes::entry(&record).err(),
        Some(data_failure(Some(join), "flight WRAM byte"))
    );
}
