#[derive(Clone, Copy, Debug)]
pub struct Registered<K> {
    pub key: K,
    pub name: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Names {
    Unique,
    Repeated,
}

#[derive(Clone, Copy, Debug)]
pub struct Registry<K: 'static> {
    entries: &'static [Registered<K>],
}

impl<K: Copy + PartialEq> Registry<K> {
    #[must_use]
    pub(crate) const fn new(entries: &'static [Registered<K>]) -> Self {
        Self { entries }
    }

    #[must_use]
    pub const fn names(&self) -> Names {
        if has_repeat(self.entries) {
            Names::Repeated
        } else {
            Names::Unique
        }
    }

    #[must_use]
    pub const fn count(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn ids(&self) -> Vec<K> {
        self.entries.iter().map(|entry| entry.key).collect()
    }

    #[must_use]
    pub fn name(&self, id: K) -> Option<&'static str> {
        let entry = self.entries.iter().find(|entry| entry.key == id)?;
        Some(entry.name)
    }

    #[must_use]
    pub fn id(&self, name: &str) -> Option<K> {
        let entry = self.entries.iter().find(|entry| entry.name == name)?;
        Some(entry.key)
    }
}

const fn has_repeat<K>(entries: &[Registered<K>]) -> bool {
    matches!(
        entries.split_first(),
        Some((entry, rest)) if has_name(rest, entry.name) || has_repeat(rest)
    )
}

const fn has_name<K>(entries: &[Registered<K>], name: &str) -> bool {
    matches!(
        entries.split_first(),
        Some((other, tail))
            if is_same_name(name.as_bytes(), other.name.as_bytes()) || has_name(tail, name)
    )
}

const fn is_same_name(left: &[u8], right: &[u8]) -> bool {
    match (left.split_first(), right.split_first()) {
        (Some((&byte, rest)), Some((&other, tail))) => byte == other && is_same_name(rest, tail),
        (None, _) | (Some(_), None) => left.is_empty() && right.is_empty(),
    }
}

#[cfg(test)]
mod tests;
