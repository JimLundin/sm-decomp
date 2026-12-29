use super::{Bundle, ErrorKind, FrameCount, Lock, RowId, Sha256, Start};

const FIXTURE: &str = include_str!("format2.toml");

fn fixture() -> Lock {
    Lock::parse(FIXTURE).expect("the fixture parses")
}

fn error(text: &str) -> ErrorKind {
    Lock::parse(text).expect_err("the text is rejected").kind
}

#[test]
fn the_fixture_reads_as_written() {
    let lock = fixture();
    assert_eq!(lock.header.oracle.emulator, "synthetic");
    assert_eq!(lock.header.oracle.version, "test 1");
    assert_eq!(
        lock.header.oracle.server.to_string(),
        "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff"
    );
    assert_eq!(lock.header.oracle.fixes, ["fix-a"]);
    assert_eq!(lock.header.bundles, []);

    let [alpha, beta] = lock.rows.as_array::<2>().expect("two rows");
    assert_eq!(alpha.id, RowId("row-alpha".to_owned()));
    assert_eq!(
        alpha.start,
        Start::Seed {
            capture: "capture-a".to_owned(),
            index: 3
        }
    );
    assert_eq!(alpha.seed_record.map(|sha| sha.0), Some([0x11; 32]));
    assert_eq!(alpha.seed_words.map(|sha| sha.0), Some([0x22; 32]));
    assert_eq!(alpha.pads.0, [0x33; 32]);
    assert_eq!(alpha.frames, FrameCount(1500));

    assert_eq!(beta.start, Start::PowerOn);
    assert_eq!(beta.seed_record, None);
    assert_eq!(beta.seed_words, None);
    assert_eq!(beta.frames, FrameCount(1000));
}

#[test]
fn the_header_reads_its_bundles_and_comments() {
    let text = FIXTURE.replacen(
        "format = 2\n",
        "format = 2 # a comment\nbundles = [{ name = \"b.tar.gz.enc\", sha256 = \"5555555555555555555555555555555555555555555555555555555555555555\" }]\n",
        1,
    );
    let lock = Lock::parse(&text).expect("parses");
    assert_eq!(
        lock.header.bundles,
        [Bundle {
            name: "b.tar.gz.enc".to_owned(),
            sha256: Sha256([0x55; 32])
        }]
    );
}

#[test]
fn ordinary_toml_tables_produce_the_same_lock_as_inline_tables() {
    let text = r#"format = 2
[oracle]
emulator = "synthetic"
version = "test 1"
server = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff"
fixes = ["fix-a"]
"#;
    assert_eq!(Lock::parse(text).unwrap().header, fixture().header);
}

struct InvalidEdit {
    source: &'static str,
    replacement: &'static str,
    expected: ErrorKind,
}

fn structure_edits() -> [InvalidEdit; 4] {
    [
        InvalidEdit {
            source: "format = 2",
            replacement: "format = 3",
            expected: ErrorKind::Format(3),
        },
        InvalidEdit {
            source: "frames = 1500\n",
            replacement: "frames = 1500\nticks = 1490\n",
            expected: ErrorKind::InvalidToml,
        },
        InvalidEdit {
            source: "frames = 1500\n",
            replacement: "frames = 1500\nframes = 1500\n",
            expected: ErrorKind::InvalidToml,
        },
        InvalidEdit {
            source: "fixes = [\"fix-a\"] }",
            replacement: "fixes = [\"fix-a\"], patches = [] }",
            expected: ErrorKind::InvalidToml,
        },
    ]
}

fn value_edits() -> [InvalidEdit; 4] {
    [
        InvalidEdit {
            source: "pads = \"3333",
            replacement: "pads = \"333X",
            expected: ErrorKind::BadSha256,
        },
        InvalidEdit {
            source: "frames = 1500\n",
            replacement: "",
            expected: ErrorKind::InvalidToml,
        },
        InvalidEdit {
            source: "start = \"capture-a:3\"",
            replacement: "start = \"capture-a\"",
            expected: ErrorKind::BadStart,
        },
        InvalidEdit {
            source: "id = \"row-beta\"",
            replacement: "id = \"row-alpha\"",
            expected: ErrorKind::DuplicateRow(RowId("row-alpha".to_owned())),
        },
    ]
}

#[test]
fn the_reader_is_strict() {
    for InvalidEdit {
        source: from,
        replacement: to,
        expected,
    } in structure_edits().into_iter().chain(value_edits())
    {
        assert_ne!(FIXTURE.find(from), None, "{from}");
        assert_eq!(error(&FIXTURE.replacen(from, to, 1)), expected, "{to}");
    }
    assert_eq!(
        error(&FIXTURE.replacen("[[row]]", "[[scenario]]", 1)),
        ErrorKind::InvalidToml
    );
    assert_eq!(
        error(&FIXTURE.replacen("start = \"power-on\"", "start = \"power\\on\"", 1)),
        ErrorKind::InvalidToml
    );
}

#[test]
fn malformed_values_are_omitted_from_diagnostics() {
    for invalid in [
        "pads = \"invalid-pin-do-not-print\"",
        "pads = { unexpected = \"invalid-pin-do-not-print\" }",
    ] {
        let text = FIXTURE.replacen(
            "pads = \"3333333333333333333333333333333333333333333333333333333333333333\"",
            invalid,
            1,
        );
        let fault = Lock::parse(&text).unwrap_err();
        assert_eq!(
            fault.to_string().find("invalid-pin-do-not-print"),
            None,
            "fault.to_string() must not contain \"invalid-pin-do-not-print\""
        );
        assert_eq!(
            format!("{fault:?}").find("invalid-pin-do-not-print"),
            None,
            "the debug form must not contain \"invalid-pin-do-not-print\""
        );
    }
}

#[test]
fn the_committed_lsnes_lock_reads() {
    const LSNES_LOCK_TEXT: &str = include_str!("../../../../scenarios/locks/lsnes.toml");
    let lock = Lock::parse(LSNES_LOCK_TEXT).expect("the committed lock parses");
    assert_eq!(lock.header.oracle.emulator, "lsnes-bsnes");
    assert_eq!(lock.header.bundles.len(), 1);
    assert_eq!(lock.rows.len(), 651);
    assert_ne!(lock.row(&RowId("area-brinstar".to_owned())), None);
    assert_ne!(lock.row(&RowId("item-morph-ball".to_owned())), None);
}
