use super::*;

const LIB: &str = "pub mod light;\nmod random;\npub use random::Number;\npub mod title {\n    \
                   pub mod inner {}\n}\n#[cfg(test)]\nmod tests;\n";

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

const LIST: &str = "# The shared mechanisms\n\n## Shared mechanisms\n\n| Mechanism | Holds |\n| --- \
                    | --- |\n| `types::light` | the screen's light |\n| `types::random` (root) | \
                    a number |\n\n## Domain modules\n\n| Module | Domain |\n| --- | --- |\n| \
                    `types::title` | the title |\n\n## Elsewhere\n\n| `types::ignored` | |\n";

#[test]
fn the_types_root_declares_its_top_level_modules_without_tests() {
    assert_eq!(declared(LIB), names(&["light", "random", "title"]));
}

#[test]
fn the_list_names_each_section_s_modules_by_their_first_cell() {
    let (shared, domain) = listed(LIST);
    assert_eq!(shared, ["light", "random"]);
    assert_eq!(domain, ["title"]);
}

#[test]
fn a_list_that_matches_the_types_passes() {
    assert_eq!(
        findings(&declared(LIB), Some(LIST), Some(LIST), &[]),
        Vec::<String>::new()
    );
}

#[test]
fn a_new_module_of_types_needs_its_row() {
    let lib = format!("{LIB}pub mod fade;\n");
    let found = findings(&declared(&lib), Some(LIST), Some(LIST), &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found.iter().all(|f| f.contains("`mod fade`")), "{found:?}");
}

#[test]
fn a_row_for_a_gone_module_and_a_row_twice_fail() {
    let lib = "pub mod light;\nmod random;\n";
    let twice = LIST.replace(
        "| `types::title` | the title |",
        "| `types::light` | again |",
    );
    let found = findings(&declared(lib), Some(&twice), Some(LIST), &[]);
    assert!(found.iter().any(|f| f.contains("twice")), "{found:?}");
    let gone = findings(&declared(lib), Some(LIST), Some(LIST), &[]);
    assert!(
        gone.iter().any(|f| f.contains("doesn't declare")),
        "{gone:?}"
    );
}

#[test]
fn the_domain_modules_only_shrink() {
    let lib = format!("{LIB}pub mod fade;\n");
    let grown = LIST.replace(
        "| `types::title` | the title |",
        "| `types::title` | the title |\n| `types::fade` | a fade |",
    );
    let found = findings(&declared(&lib), Some(&grown), Some(LIST), &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found.iter().all(|f| f.contains("only shrink")), "{found:?}");
    let shared = grown.replace("| `types::fade` | a fade |", "").replace(
        "| `types::random` (root) | a number |",
        "| `types::random` (root) | a number |\n| `types::fade` | a fade |",
    );
    assert_eq!(
        findings(&declared(&lib), Some(&shared), Some(LIST), &[]),
        Vec::<String>::new()
    );
}

#[test]
fn a_missing_list_fails() {
    let found = findings(&declared(LIB), None, None, &[]);
    assert!(found.iter().all(|f| f.contains("is missing")), "{found:?}");
}

const SPEC_PATH: &str = "docs/behaviours/screens-flight.md";

fn check_header(spec: &str) -> Vec<String> {
    findings(
        &declared(LIB),
        Some(LIST),
        Some(LIST),
        &[(SPEC_PATH.to_owned(), spec.to_owned())],
    )
}

#[test]
fn the_spec_names_listed_shared_mechanisms_or_none() {
    assert_eq!(
        check_header("# Flight\n\n## Header\n\nMechanisms: `types::light`, types::random\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        check_header("# Flight\n\nMechanisms: none\n"),
        Vec::<String>::new()
    );
}

#[test]
fn missing_header_declarations_fail_even_if_a_body_entry_names_a_mechanism() {
    let header = "# Flight\n\n## Header\n\n````text\n```\nMechanisms: types::light\n````\n";
    let body = "## Flight\n\nMechanisms: types::light\n";
    let found = check_header(&format!("{header}{body}"));
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn only_shared_mechanism_names_are_accepted() {
    for name in ["types::missing", "types::title", "none, types::light", ""] {
        let found = check_header(&format!("# Flight\n\n## Header\n\nMechanisms: {name}\n"));
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
