use super::*;

fn rule(name: &str) -> &'static Rule {
    RULES
        .iter()
        .find(|rule| rule.name.starts_with(name))
        .unwrap()
}

#[test]
fn each_scan_finds_its_forms_and_passes_their_neighbours() {
    let cases: [(&str, &str, bool); 16] = [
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
    ];
    for (name, line, found) in cases {
        assert_eq!(matches(rule(name), line), found, "{name}: {line}");
    }
}

#[test]
fn a_public_doc_with_an_address_is_found_and_a_private_one_is_not() {
    let text = "/// Reads $7E:0AF6.\n#[derive(Debug)]\npub struct A;\n/// Reads $0AF6.\nfn b() {}\n\
                    /// Bank `$80` holds it.\nVariant,\n//! Module at bank $8F.\n";
    let mut findings = Vec::new();
    doc_addresses("a.rs", text, &mut findings);
    assert_eq!(
        findings,
        [
            "rule 6 (no address in a public doc): a.rs:1: /// Reads $7E:0AF6.",
            "rule 6 (no address in a public doc): a.rs:6: /// Bank `$80` holds it.",
            "rule 6 (no address in a public doc): a.rs:8: //! Module at bank $8F.",
        ]
    );
}

#[test]
fn a_build_script_outside_crates_io_is_found_by_its_name_allowed_or_not() {
    let metadata = r#"{"packages": [
            {"id": "serde", "name": "serde", "version": "1.0.229", "source": "registry+https://github.com/rust-lang/crates.io-index",
             "targets": [{"kind": ["custom-build"], "edition": "2021", "doctest": true, "n": -1.5e3}]},
            {"id": "quote", "name": "quote", "version": "9.9.9", "source": "git+https://example.com/quote?rev=1#abc",
             "targets": [{"kind": ["lib"]}, {"kind": ["custom-build"]}]},
            {"id": "proc-macro2", "name": "proc-macro2", "version": "1.0.107", "source": null, "targets": [{"kind": ["custom-build"]}]},
            {"id": "other", "name": "other", "version": "0.1.0", "source": "git+https://example.com/other#def",
             "targets": [{"kind": ["custom-build"]}]},
            {"id": "plain", "name": "plain", "version": "0.1.0", "source": null, "targets": [{"kind": ["lib"]}]},
            {"id": "say", "name": "say \"hi\"\u00e9", "version": "0.1.0", "source": null, "targets": []}
        ], "workspace_members": [], "resolve": {"nodes": []}, "version": 1}"#;
    let allowed = [
        "serde@1.0.229".to_owned(),
        "quote".to_owned(),
        "proc-macro2:^1".to_owned(),
    ];
    assert_eq!(
        build_script_findings(&parse_metadata(metadata.as_bytes()).unwrap(), &allowed),
        [
            "build script allowed outside crates.io: quote@9.9.9 from git+https://example.com/quote?rev=1#abc",
            "build script allowed outside crates.io: proc-macro2@1.0.107 from a path",
            "build script outside crates.io: other@0.1.0 from git+https://example.com/other#def",
        ]
    );
}

#[test]
fn unreadable_metadata_is_an_error() {
    assert!(parse_metadata(br#"{"packages": [}"#).is_err());
    assert!(parse_metadata(br#"{"packages": ["#).is_err());
}

const WORKSPACE: &[u8] = br#"{
    "packages": [
        {"id": "path+engine", "name": "engine", "version": "0.1.0", "targets": []},
        {"id": "path+types", "name": "types", "version": "0.1.0", "targets": []},
        {"id": "registry+types", "name": "types", "version": "0.1.0", "targets": []}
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

#[test]
fn serde_json_is_only_a_dependency_of_tools() {
    let metadata = br#"{
        "packages": [
            {"id": "app#1", "name": "app", "version": "1", "targets": []},
            {"id": "tools#1", "name": "tools", "version": "1", "targets": []},
            {"id": "runtime#1", "name": "runtime", "version": "1", "targets": []},
            {"id": "serde_json#1", "name": "serde_json", "version": "1", "targets": []}
        ],
        "workspace_members": ["app#1", "tools#1", "runtime#1"],
        "resolve": {"nodes": [
            {"id": "app#1", "dependencies": ["tools#1"]},
            {"id": "tools#1", "dependencies": ["serde_json#1"]},
            {"id": "runtime#1", "dependencies": ["serde_json#1"]},
            {"id": "serde_json#1", "dependencies": []}
        ]}
    }"#;
    assert_eq!(
        json_dependency_findings(&parse_metadata(metadata).unwrap()),
        [
            "serde_json is restricted to tooling: app",
            "serde_json is restricted to tooling: runtime",
        ]
    );
}
