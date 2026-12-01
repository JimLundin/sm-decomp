mod routes;
#[path = "../../src/bin/cleanroom/salted.rs"]
mod salted;

use routes::PLAIN_ROUTES;

#[test]
fn the_binary_holds_no_route_in_plain_text() {
    let binary = std::fs::read(env!("CARGO_BIN_EXE_cleanroom"))
        .unwrap()
        .to_ascii_lowercase();
    let text = String::from_utf8_lossy(&binary);
    for plain in PLAIN_ROUTES {
        assert_eq!(*plain, plain.to_ascii_lowercase(), "markers are lowercase");
        assert!(!text.contains(plain), "the binary holds {plain}");
    }
}

#[test]
fn the_binary_holds_no_route_hash() {
    let salt = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/cleanroom/scan_lexicon/salt"
    ))
    .unwrap();
    let mut hashes: Vec<u64> = PLAIN_ROUTES
        .iter()
        .flat_map(|plain| {
            [
                salted::hash(salt.trim(), plain),
                salted::hash("route", plain),
            ]
        })
        .flat_map(|hash| [hash, hash.swap_bytes()])
        .collect();
    hashes.sort_unstable();
    let binary = std::fs::read(env!("CARGO_BIN_EXE_cleanroom")).unwrap();
    let held = binary
        .windows(8)
        .filter_map(|window| window.try_into().ok().map(u64::from_le_bytes))
        .find(|word| hashes.binary_search(word).is_ok());
    assert_eq!(held, None, "the binary holds a route marker's hash");
}

#[test]
fn the_host_relay_keeps_the_name_scan_protocol() {
    use std::fs;
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    let root = std::env::temp_dir().join(format!("relay-names-{}", std::process::id()));
    let lexicon = root.join("tools/cleanroom/scan_lexicon");
    let lane = root.join("fixture.lane");
    fs::create_dir_all(&lexicon).unwrap();
    fs::create_dir_all(&lane).unwrap();
    fs::write(lane.join("export-root"), "fixture\n").unwrap();
    fs::write(lexicon.join("salt"), "fixture\n").unwrap();
    fs::write(
        lexicon.join("names"),
        format!("{:016x}\n", salted::hash("fixture", "u:sprocket")),
    )
    .unwrap();
    for name in ["addresses", "codes", "fields", "routes"] {
        fs::write(lexicon.join(name), "").unwrap();
    }
    fs::write(root.join("tools/cleanroom/scan_allow.txt"), "").unwrap();
    let invoke = |command: &str, head: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cleanroom"))
            .arg(command)
            .arg(&lane)
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let request = format!("[[file]]\npath = 'fixture.md'\nhead = '{head}'\n");
        let _ = child.stdin.take().unwrap().write_all(request.as_bytes());
        child.wait_with_output().unwrap()
    };
    let clean = invoke("--relay-names", "socket");
    let hit = invoke("--relay-names", "sprocket");
    let removed = invoke("names", "sprocket");
    fs::remove_dir_all(root).unwrap();

    assert_eq!(clean.status.code(), Some(0));
    assert_eq!(clean.stdout, b"fixture.md\t0\t\t7\n");
    assert_eq!(hit.status.code(), Some(1));
    assert_eq!(hit.stdout, b"fixture.md\t1\t1\t9\n");
    assert_eq!(removed.status.code(), Some(2));
}
