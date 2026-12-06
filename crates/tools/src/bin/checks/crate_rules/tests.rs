use super::*;

fn rule(name: &str) -> &'static Rule {
    RULES
        .iter()
        .find(|rule| rule.name.starts_with(name))
        .unwrap()
}

#[test]
fn each_scan_finds_its_forms_and_passes_their_neighbours() {
    let cases: [(&str, &str, bool); 20] = [
        ("rule 4", "let probes = 1;", true),
        ("rule 4", "struct Observer;", true),
        ("rule 4", "let probed = 1;", false),
        ("rule 5", "const A: u32 = 0x7E_0AF6;", true),
        ("rule 5", "let a = 0x7f1234;", true),
        ("rule 5", "let a = 0x7E12345;", false),
        ("rule 5", "at $80:8000", true),
        ("rule 5", "let a = 0x9F_8000;", true),
        ("rule 5", "let a = 0x2100;", true),
        ("rule 5", "let a = 0x4380;", false),
        ("rule 5", "let a = 0x4372;", true),
        ("K8", "#![ expect (clippy::x)]", true),
        ("K8", "#[expected]", false),
        ("K9", "fn func_80_8000() {}", true),
        ("K9", "fn my_func_808000() {}", false),
        ("K9", "fn loc_8080001() {}", false),
        ("I7", "use data::rom::Rom;", true),
        ("I7", "let layout = import::save_files::load(rom)?;", true),
        ("I7", "use data::room::Area;", false),
        ("I7", "use world_import::Rows;", false),
    ];
    for (name, line, found) in cases {
        assert_eq!(matches(rule(name), line), found, "{name}: {line}");
    }
}

#[test]
fn unreadable_metadata_is_an_error() {
    assert!(parse_metadata(br#"{"packages": [}"#).is_err());
    assert!(parse_metadata(br#"{"packages": ["#).is_err());
}

const WORKSPACE: &[u8] = br#"{
    "packages": [
        {"id": "path+engine", "name": "engine"},
        {"id": "path+types", "name": "types"},
        {"id": "registry+types", "name": "types"}
    ],
    "workspace_members": ["path+engine", "path+types"],
    "resolve": {"nodes": [
        {"id": "path+engine", "dependencies": ["path+types"]},
        {"id": "path+types", "dependencies": ["registry+types"]},
        {"id": "registry+types", "dependencies": []}
    ]}
}"#;

const CRATE_TABLE: &str = "| Crate | Owns | Workspace dependencies |
| --- | --- | --- |
| `engine` | Runs the game. | `types` |
| `types` | Shared types. | none |
";

#[test]
fn crate_inventory_matches_workspace_member_edges() {
    let metadata = parse_metadata(WORKSPACE).unwrap();
    assert_eq!(
        inventory::findings(&metadata, CRATE_TABLE).unwrap(),
        Vec::<String>::new(),
    );
}

#[test]
fn crate_inventory_requires_a_row_for_each_workspace_member() {
    let metadata = parse_metadata(WORKSPACE).unwrap();
    let missing = CRATE_TABLE.replace("| `types` | Shared types. | none |\n", "");
    assert_eq!(inventory::findings(&metadata, &missing).unwrap().len(), 1);
}

#[test]
fn crate_inventory_rejects_missing_and_stale_dependencies() {
    let metadata = parse_metadata(WORKSPACE).unwrap();
    let missing = CRATE_TABLE.replace("| `types` |\n", "| none |\n");
    let stale = CRATE_TABLE.replace("| none |", "| `engine` |");
    for readme in [missing, stale] {
        assert_eq!(inventory::findings(&metadata, &readme).unwrap().len(), 1);
    }
}
