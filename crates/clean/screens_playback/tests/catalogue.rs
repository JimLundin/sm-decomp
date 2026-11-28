//! The catalogue checked against the spec (`docs/behaviours/screens-playback.md`): one behaviour
//! per spec entry, in the spec's order.

#[cfg(test)]
mod catalogue {
    use screens_playback::catalogue;

    const SPEC: &str = include_str!("../../../../docs/behaviours/screens-playback.md");

    #[test]
    fn the_catalogue_matches_the_spec() {
        let catalogue = catalogue();
        let spec_entries: Vec<&str> = SPEC
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .collect();
        let catalogued: Vec<String> = catalogue.values().map(|b| format!("{:?}", b.id)).collect();
        assert_eq!(catalogued, spec_entries, "one behaviour per spec entry");
    }
}
