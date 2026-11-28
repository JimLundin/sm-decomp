//! The catalogue checked against the spec (`docs/behaviours/screens-discovery.md`): one entry per
//! spec entry, in the spec's order.

#[cfg(test)]
mod catalogue {
    use screens_discovery::catalogue::{BehaviourId, catalogue};

    #[test]
    fn the_catalogue_matches_the_spec() {
        let spec = include_str!("../../../../docs/behaviours/screens-discovery.md");
        let headings: Vec<&str> = spec
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .collect();
        assert_eq!(headings, entry_names());
    }

    /// The catalogue's entry ids, in its order.
    fn entry_names() -> Vec<String> {
        catalogue()
            .into_iter()
            .map(|(id, _): (BehaviourId, _)| format!("{id:?}"))
            .collect()
    }
}
