use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Staged<T, Visible> {
    pub prepared: T,
    pub published: Visible,
}

pub type DoubleBuffer<T> = Staged<T, T>;

impl<T: Clone> DoubleBuffer<T> {
    pub(crate) fn install(&mut self, next: Option<T>, timing: PassagePublication) {
        if let Some(prepared) = next {
            self.prepared = prepared;
        }
        if let Some(visible) = published(&self.prepared, timing) {
            self.published.clone_from(visible);
        }
    }
}

impl<'a, T: Clone> Staged<&'a T, Option<&'a T>> {
    pub(crate) fn retaining(
        prepared: &'a T,
        published: &'a mut Option<T>,
        timing: PassagePublication,
    ) -> Self {
        if let Some(visible) = self::published(prepared, timing) {
            *published = Some(visible.clone());
        }
        Self {
            prepared,
            published: published.as_ref(),
        }
    }
}

pub(crate) fn published<T>(prepared: T, timing: PassagePublication) -> Option<T> {
    if timing.should_publish() {
        Some(prepared)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
