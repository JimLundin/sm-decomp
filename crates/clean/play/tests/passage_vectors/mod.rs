use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum CutCompletion {
    Overrun,
    Finished,
}

pub(super) fn vector_context(id: &str, source: &str, entries: &[String]) -> String {
    format!("{id} ({source}, entries {entries:?})")
}
