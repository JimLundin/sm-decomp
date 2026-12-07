use super::*;

const LIB: &str = "pub mod light;\nmod random;\npub use random::Number;\npub mod title {\n    \
                   pub mod inner {}\n}\n#[cfg(test)]\nmod tests;\n";

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

const LIST: &str = "# The shared mechanisms\n\n## Shared mechanisms\n\n| Mechanism | Holds |\n| --- \
                    | --- |\n| `render::light` | the screen's light |\n| `types::random` (root) | \
                    a number |\n\n## Domain modules\n\n| Module | Domain |\n| --- | --- |\n| \
                    `types::title` | the title |\n\n## Elsewhere\n\n| `types::ignored` | |\n";

const RENDER: &str = "pub mod light;\n";

fn both(types: &str) -> BTreeSet<String> {
    let mut all = qualified("types", types);
    all.extend(qualified("render", RENDER));
    all
}

const TYPES_LIB: &str = "mod random;\npub mod title {}\n";

#[test]
fn the_types_root_declares_its_top_level_modules_without_tests() {
    assert_eq!(declared(LIB), names(&["light", "random", "title"]));
    assert_eq!(qualified("render", RENDER), names(&["render::light"]));
}

#[test]
fn the_list_names_each_section_s_modules_by_their_first_cell() {
    let (shared, domain) = listed(LIST);
    assert_eq!(shared, ["render::light", "types::random"]);
    assert_eq!(domain, ["types::title"]);
}

#[test]
fn a_list_that_matches_the_types_passes() {
    assert_eq!(
        findings(&both(TYPES_LIB), LIST, Some(LIST), &[]),
        Vec::<String>::new()
    );
}

#[test]
fn a_new_module_of_types_needs_its_row() {
    let lib = format!("{TYPES_LIB}pub mod fade;\n");
    let found = findings(&both(&lib), LIST, Some(LIST), &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found.iter().all(|f| f.contains("`types::fade`")),
        "{found:?}"
    );
}

#[test]
fn a_row_for_a_gone_module_fails() {
    let found = findings(&both("mod random;\n"), LIST, Some(LIST), &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found.iter().all(|f| f.contains("doesn't declare")),
        "{found:?}"
    );
}

#[test]
fn the_domain_modules_only_shrink() {
    let lib = format!("{TYPES_LIB}pub mod fade;\n");
    let grown = LIST.replace(
        "| `types::title` | the title |",
        "| `types::title` | the title |\n| `types::fade` | a fade |",
    );
    let found = findings(&both(&lib), &grown, Some(LIST), &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found.iter().all(|f| f.contains("only shrink")), "{found:?}");
    let shared = grown.replace("| `types::fade` | a fade |", "").replace(
        "| `types::random` (root) | a number |",
        "| `types::random` (root) | a number |\n| `types::fade` | a fade |",
    );
    assert_eq!(
        findings(&both(&lib), &shared, Some(LIST), &[]),
        Vec::<String>::new()
    );
}

const SPEC_PATH: &str = "docs/behaviours/screens-flight.md";

fn check_header(spec: &str) -> Vec<String> {
    findings(
        &both(TYPES_LIB),
        LIST,
        Some(LIST),
        &[(SPEC_PATH.to_owned(), spec.to_owned())],
    )
}

#[test]
fn the_spec_names_listed_shared_mechanisms_or_none() {
    assert_eq!(
        check_header("# Flight\n\n## Header\n\nMechanisms: `render::light`, types::random\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        check_header("# Flight\n\nMechanisms: none\n"),
        Vec::<String>::new()
    );
}

#[test]
fn missing_header_declarations_fail_even_if_a_body_entry_names_a_mechanism() {
    let header = "# Flight\n\n## Header\n\n````text\n```\nMechanisms: render::light\n````\n";
    let body = "## Flight\n\nMechanisms: render::light\n";
    let found = check_header(&format!("{header}{body}"));
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn only_shared_mechanism_names_are_accepted() {
    for name in [
        "types::missing",
        "types::title",
        "types::light",
        "none, render::light",
        "",
    ] {
        let found = check_header(&format!("# Flight\n\n## Header\n\nMechanisms: {name}\n"));
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
