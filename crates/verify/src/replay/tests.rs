use super::{Sources, index::Index, result::Outcome, run};
use std::io::Write;

#[track_caller]
pub(super) fn write_word(wram: &mut [u8], at: usize, value: u16) {
    wram.get_mut(at..)
        .and_then(<[u8]>::first_chunk_mut::<2>)
        .expect("fixture word must fit in WRAM")
        .copy_from_slice(&value.to_le_bytes());
}

pub(super) struct FixtureWram {
    bytes: Vec<u8>,
}

impl FixtureWram {
    pub(super) fn blank() -> Self {
        Self::from_bytes(Vec::from_iter(std::iter::repeat_n(0, 0x20000)))
    }

    pub(super) const fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    #[track_caller]
    pub(super) fn word(mut self, at: usize, value: u16) -> Self {
        write_word(&mut self.bytes, at, value);
        self
    }

    pub(super) fn bytes(self) -> Vec<u8> {
        self.bytes
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Word {
    pub(crate) offset: usize,
    pub(crate) value: u16,
}

impl Word {
    fn byte(&self, at: usize) -> Option<u8> {
        at.checked_sub(self.offset)
            .and_then(|index| self.value.to_le_bytes().get(index).copied())
    }
}

fn byte_at(words: &[Word], at: usize) -> u8 {
    words
        .iter()
        .rev()
        .find_map(|word| word.byte(at))
        .unwrap_or(0)
}

pub(crate) fn filled(length: usize, words: &[Word]) -> Vec<u8> {
    (0..length).map(|at| byte_at(words, at)).collect()
}

#[test]
fn missing_native_data_fails_before_any_cut_is_credited() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "audio/native-control")
        .unwrap();
    let result = run(case, &Sources::default());
    assert!(matches!(result.outcome, Outcome::DataFailure { .. }));
    assert_eq!(result.counts.cuts, 0);
}

#[test]
fn directly_constructed_invalid_recipe_cannot_reach_admission() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let mut case = index.cases.first().unwrap().clone();
    case.expectations.fields.clear();
    case.expectations.outputs.clear();
    let result = run(&case, &Sources::default());
    assert_eq!(
        result.outcome,
        Outcome::DataFailure {
            cut: None,
            source: "case execution recipe".to_owned()
        }
    );
    assert_eq!(result.counts, super::result::Counts::default());
}
#[test]
#[ignore = "private pinned native capture"]
fn native_control_production_receipt() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "audio/native-control")
        .unwrap();
    let native = std::env::var_os("SM_AUDIO_NATIVE")
        .map(std::path::PathBuf::from)
        .unwrap();
    let result = run(
        case,
        &Sources {
            native,
            rom: std::env::var_os("SM_ROM").unwrap().into(),
            ..Sources::default()
        },
    );
    let receipt = toml::to_string(&result).unwrap();
    std::io::stdout()
        .lock()
        .write_all(receipt.as_bytes())
        .unwrap();
    assert_eq!(result.outcome, Outcome::Pass);
    assert_eq!(result.counts.cuts, 184);
    assert_eq!(result.counts.fields, 8629);
    assert_eq!(result.counts.replies, 724);
    assert_eq!(result.counts.outputs, 1276);
    assert_eq!(result.counts.restorations, 184);
}
#[test]
#[ignore = "private pinned indexed captures"]
fn indexed_recorded_case_receipt() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let id = std::env::var("SM_REPLAY_CASE").expect("set SM_REPLAY_CASE to an indexed capture");
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == id)
        .unwrap();
    let path = |name| {
        std::env::var_os(name)
            .map(std::path::PathBuf::from)
            .unwrap_or_default()
    };
    let sources = Sources {
        cache: path("SM_CACHE"),
        bundle: path("SM_BUNDLE"),
        rom: path("SM_ROM"),
        native: path("SM_AUDIO_NATIVE"),
        lock: replay_lock(),
    };
    let result = run(case, &sources);
    std::io::stdout()
        .lock()
        .write_all(toml::to_string(&result).unwrap().as_bytes())
        .unwrap();
    assert_eq!(result.outcome, Outcome::Pass);
}

fn replay_lock() -> std::path::PathBuf {
    let Some(path) = std::env::var_os("SM_LOCK") else {
        return std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scenarios/locks/lsnes.toml");
    };
    path.into()
}
