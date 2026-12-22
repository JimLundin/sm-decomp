use super::lag_log::{self, FrameInput, LagFrame};
use super::requests::{CorpusRequest, LagComparison, MovieRequest, RequestError, SeedReport};
use super::{RoomSeed, movie, save_due};
use crate::record::room_seeds::Room;
use std::path::{Path, PathBuf};

const fn room_seed(room_index: u32, room: u32, movie_frame: u64) -> RoomSeed {
    RoomSeed {
        room_index,
        room: Room(room),
        movie_frame,
        nmi: None,
    }
}

fn lag_log_bytes(records: &[[u16; 7]]) -> Vec<u8> {
    let mut bytes = b"SMLAGLOG".to_vec();
    bytes.extend(2u16.to_le_bytes());
    for (record, frame) in records.iter().zip(1u32..) {
        bytes.extend(frame.to_le_bytes());
        bytes.extend(record.iter().flat_map(|word| word.to_le_bytes()));
    }
    bytes
}

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn malformed_trace_bounds_fall_back_to_the_first_frame() {
    assert_eq!(super::trace_frame("17"), 17);
    assert_eq!(super::trace_frame("NaN"), super::FIRST_TRACE_FRAME);
}

#[test]
fn movie_options_parse_without_opening_paths() {
    let request = MovieRequest::parse(&args(&[
        "missing.rom",
        "missing.inputs",
        "--frames",
        "100",
        "--seeds",
        "missing.toml",
        "seeds",
        "--native-seeds",
        "missing-native.toml",
        "native",
        "--from",
        "missing.state",
        "40",
        "--ladder",
        "30",
        "ladder",
        "--from-ladder",
        "missing-ladder",
        "--lag-log",
        "missing-lag.log",
        "--watch",
        "10",
        "5",
        "--trace",
        "20",
        "25",
        "808000,818001",
        "--positions-only",
        "--ranges",
        "--no-memories",
        "--ppu",
        "--streams",
    ]))
    .unwrap();
    assert_eq!(request.frames, Some(100));
    assert_eq!(
        request.start,
        super::requests::MovieStart::Saved {
            state: PathBuf::from("missing.state"),
            frame: 40
        }
    );
    assert_eq!(request.watch, Some((10, 5)));
    assert_eq!(
        request.trace,
        Some((20, 25, Vec::from([0x80_8000, 0x81_8001])))
    );
    assert_eq!(request.cutting, Some((30, PathBuf::from("ladder"))));
    assert_eq!(request.native.len(), 1);
    assert_eq!(request.capture, crate::lsnes::Capture::Registers);
    assert_eq!(request.lag_comparison, LagComparison::Positions);
    assert_eq!(request.seed_report, SeedReport::Ranges);
    assert_eq!(request.streams, Some(crate::Streams::PpuAndApuLog));
}

#[test]
fn movie_repeated_options_keep_last_values_and_accumulate_native_lists() {
    let request = MovieRequest::parse(&args(&[
        "rom",
        "pads",
        "--frames",
        "10",
        "--frames",
        "20",
        "--from",
        "one",
        "3",
        "--from",
        "two",
        "7",
        "--seeds",
        "one.toml",
        "one",
        "--seeds",
        "two.toml",
        "two",
        "--native-seeds",
        "one.toml",
        "one",
        "--native-seeds",
        "two.toml",
        "two",
        "--streams",
        "--ppu",
    ]))
    .unwrap();
    assert_eq!(request.frames, Some(20));
    assert_eq!(
        request.start,
        super::requests::MovieStart::Saved {
            state: PathBuf::from("two"),
            frame: 7
        }
    );
    assert_eq!(
        request.seeds,
        Some((PathBuf::from("two.toml"), PathBuf::from("two")))
    );
    assert_eq!(request.native.len(), 2);
    assert_eq!(request.streams, Some(crate::Streams::PpuAndApuLog));
}

#[test]
fn superseded_missing_input_is_replaced_by_the_effective_input() {
    let directory =
        std::env::temp_dir().join(format!("oracle-cli-effective-input-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let missing = directory.join("missing.toml");
    let effective = directory.join("effective.toml");
    std::fs::write(
        &effective,
        "[[seed]]\nroom_index = 1\nroom = \"1234\"\nmovie_frame = 40\n",
    )
    .unwrap();
    let values = [
        "rom".to_owned(),
        "pads".to_owned(),
        "--seeds".to_owned(),
        missing.to_string_lossy().into_owned(),
        "unused".to_owned(),
        "--seeds".to_owned(),
        effective.to_string_lossy().into_owned(),
        "used".to_owned(),
    ];
    let request = MovieRequest::parse(&values).unwrap();
    let (table, destination) = request.seeds.unwrap();
    assert_eq!(table, effective);
    assert_eq!(destination, PathBuf::from("used"));
    assert!(!missing.exists());
    assert_eq!(super::room_seeds(&table, &destination).unwrap().len(), 1);
    std::fs::remove_file(effective).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn movie_missing_and_malformed_operands_return_errors() {
    let tail_cases: &[&[&str]] = &[
        &["--frames"],
        &["--frames", "no"],
        &["--seeds", "table"],
        &["--native-seeds", "table"],
        &["--from", "state"],
        &["--from", "state", "no"],
        &["--initial-movie"],
        &["--ladder", "0", "dir"],
        &["--ladder", "1"],
        &["--from-ladder"],
        &["--watch", "1"],
        &["--trace", "1", "2"],
        &["--trace", "1", "2", "no"],
        &["--trace", "1", "2", "ffffff,1000000"],
        &["--trace", "1", "2", "90::0000"],
        &["--trace", "1", "2", "$90:0000"],
        &["--lag-log"],
        &["--unknown"],
    ];
    for tail in tail_cases {
        let mut values = Vec::from(["rom", "pads"]);
        values.extend_from_slice(tail);
        assert!(matches!(
            MovieRequest::parse(&args(&values)),
            Err(RequestError::Invalid(_))
        ));
    }
}

#[test]
fn movie_initial_movie_starts_at_power_on_and_cannot_resume_a_ladder() {
    let opts = [
        "missing.rom",
        "missing.inputs",
        "--initial-movie",
        "initial.lsmv",
    ];
    let request = MovieRequest::parse(&args(&opts)).unwrap();
    assert_eq!(
        request.start,
        super::requests::MovieStart::InitialMovie(PathBuf::from("initial.lsmv"))
    );
    let mut resume = opts.to_vec();
    resume.extend_from_slice(&["--from", "start.lss", "100"]);
    assert!(matches!(
        movie(&args(&resume)),
        Err(RequestError::Compatibility)
    ));
    let mut options = opts.to_vec();
    options.extend_from_slice(&[
        "--native-seeds",
        "native.toml",
        "native",
        "--from-ladder",
        "ladder",
    ]);
    assert!(matches!(
        movie(&args(&options)),
        Err(RequestError::Compatibility)
    ));
}

#[test]
fn movie_from_ladder_without_native_seeds_is_rejected_before_acquisition() {
    assert!(matches!(
        movie(&args(&[
            "missing.rom",
            "missing.inputs",
            "--from-ladder",
            "dir"
        ])),
        Err(RequestError::Compatibility)
    ));
}

#[test]
fn corpus_options_parse_without_acquiring_outputs() {
    let request = CorpusRequest::parse(&args(&[
        "missing.rom",
        "missing.lock",
        "missing.data",
        "--only",
        "one",
        "--only",
        "two",
        "--limit",
        "4",
        "--shard",
        "1/3",
        "--watch-words",
        "$1234,abcd",
        "--watch-pcs",
        "$80:8000,818000,$+00:80AA",
        "--cache",
        "missing.cache",
    ]))
    .unwrap();
    assert_eq!(request.only, ["one", "two"]);
    assert_eq!(request.limit, 4);
    assert!(request.shard.includes(1) && request.shard.includes(4));
    assert!(!request.shard.includes(2));
    assert_eq!(request.watched, [0x1234, 0xabcd]);
    assert_eq!(request.watched_pcs, [0x80_8000, 0x81_8000, 0x00_80aa]);
}

#[test]
fn corpus_repeated_options_keep_the_last_selection_and_accumulate_watches() {
    let request = CorpusRequest::parse(&args(&[
        "rom",
        "lock",
        "data",
        "--limit",
        "3",
        "--limit",
        "4",
        "--shard",
        "1/2",
        "--shard",
        "0/3",
        "--watch-words",
        "1",
        "--watch-words",
        "2",
    ]))
    .unwrap();
    assert_eq!(request.limit, 4);
    assert_eq!(request.watched, [1, 2]);
    assert!(request.shard.includes(0) && request.shard.includes(3));
}

#[test]
fn corpus_invalid_shards_are_rejected_before_running_rows() {
    for shard in ["0/0", "1/0", "1/1", "3/2", "-1/2", "0/no", "0/2/3"] {
        assert!(matches!(
            CorpusRequest::parse(&args(&["rom", "lock", "data", "--shard", shard])),
            Err(RequestError::Shard)
        ));
    }
    let request = CorpusRequest::parse(&args(&["rom", "lock", "data", "--shard", "0/1"])).unwrap();
    assert!(request.shard.includes(usize::MAX));
}

#[test]
fn corpus_missing_operands_and_compatibility_are_rejected() {
    for option in [
        "--only",
        "--shard",
        "--limit",
        "--record",
        "--record-v2",
        "--native-seeds",
        "--watch-words",
        "--watch-pcs",
        "--frame-pads",
        "--from-frame-pads",
        "--cache",
    ] {
        assert!(CorpusRequest::parse(&args(&["rom", "lock", "data", option])).is_err());
    }
    let tail_cases: &[&[&str]] = &[
        &["--watch-words", "$1ffff"],
        &["--watch-pcs", "$1000000"],
        &["--watch-pcs", "90::0000"],
        &["--watch-pcs", "$$01:0000"],
        &["--cache", "dir", "--no-memories"],
    ];
    for tail in tail_cases {
        let mut values = Vec::from(["rom", "lock", "data"]);
        values.extend_from_slice(tail);
        assert!(CorpusRequest::parse(&args(&values)).is_err());
    }
}

#[test]
fn a_lag_log_reads_a_record_a_movie_frame() {
    let log = lag_log::parse(&lag_log_bytes(&[
        [1, 2, u16::from_le_bytes(*b"LG"), 4, 5, 6, 7],
        [8, 9, u16::from_le_bytes(*b"RD"), 11, 12, 13, 14],
    ]))
    .unwrap();
    assert_eq!(
        log,
        [
            LagFrame {
                frame_counter: 1,
                nmi_counter: 2,
                input: FrameInput::Unread,
                game_state: 4,
                room: 5,
                x: 6,
                y: 7
            },
            LagFrame {
                frame_counter: 8,
                nmi_counter: 9,
                input: FrameInput::Read,
                game_state: 11,
                room: 12,
                x: 13,
                y: 14
            }
        ]
    );
}

#[test]
fn a_lag_log_of_another_version_order_or_length_is_refused_without_its_contents() {
    let good = lag_log_bytes(&[
        [41267, 0, u16::from_le_bytes(*b"RD"), 0, 0, 0, 0],
        [0, 0, u16::from_le_bytes(*b"RD"), 0, 0, 0, 0],
    ]);
    let mut version = good.clone();
    version[8] = 1;
    let mut order = good.clone();
    order[10] = 7;
    let mut lag = good.clone();
    lag[18] = 2;
    let short = &good[..good.len() - 1];
    let mut surplus = good.clone();
    surplus.push(0);
    let mut retired_tags = good.clone();
    retired_tags[18..20].copy_from_slice(&[1, 0]);
    for (bytes, expected) in [
        (&good[1..], "not an lsnes lag log"),
        (&version[..], "lag log version 1, this oracle reads 2"),
        (&order[..], "record 1: not movie frame 1"),
        (&lag[..], "record 1: unknown input tag"),
        (&retired_tags[..], "record 1: unknown input tag"),
        (short, "17 bytes after the last whole record"),
        (&surplus[..], "1 bytes after the last whole record"),
        (&good[..10], "no frames"),
    ] {
        assert_eq!(lag_log::parse(bytes).unwrap_err(), expected);
    }
}

#[test]
fn a_lag_log_covers_the_requested_movie_frames() {
    assert_eq!(lag_log::check_coverage(4, 0..4), Ok(()));
    assert_eq!(lag_log::check_coverage(5, 0..4), Ok(()));
    assert_eq!(lag_log::check_coverage(5, 3..5), Ok(()));
    assert_eq!(
        lag_log::check_coverage(3, 2..4),
        Err("lag log ends at movie frame 3, need frame 4".into())
    );
    assert_eq!(lag_log::check_coverage(1, 4..4), Ok(()));
}

#[test]
fn native_save_uses_absolute_movie_step_when_resumed() {
    let lists = Vec::from([(Vec::from([room_seed(1, 1, 41)]), PathBuf::from("native"))]);
    assert!(save_due(&lists, None, (40, 100)));
    assert!(!save_due(&lists, None, (0, 100)));
    assert!(!save_due(&lists, None, (41, 100)));
}

#[test]
fn movie_lag_log_and_positions_only_report_the_compared_fields() {
    use super::movie_report::lag_difference;
    use crate::Beam;

    let mut record = crate::record::lsnes::blank();
    record.wram = vec![0; 0x1000].into_boxed_slice();
    record.wram[0x05b6..0x05b8].copy_from_slice(&41267_u16.to_le_bytes());
    record.wram[0x0af6..0x0af8].copy_from_slice(&54128_u16.to_le_bytes());
    record.wait_entry = Some(Beam { v: 283, h: 1179 });
    let row = lag_log::parse(&lag_log_bytes(&[[
        49712,
        0,
        u16::from_le_bytes(*b"LG"),
        0,
        0,
        31805,
        0,
    ]]))
    .unwrap()[0];
    let payloads = ["41267", "54128", "49712", "31805", "283", "1179"];

    for comparison in [LagComparison::Full, LagComparison::Positions] {
        let mut command = args(&["rom", "inputs", "--lag-log", "lag.log"]);
        if comparison == LagComparison::Positions {
            command.push("--positions-only".to_owned());
        }
        let request = MovieRequest::parse(&command).unwrap();
        assert!(request.lag_log.is_some());
        let report = lag_difference(47, &record, &row, request.lag_comparison)
            .unwrap()
            .unwrap();
        assert!(report.contains("frame 47"));
        assert!(report.contains("Samus X"));
        assert_eq!(
            report.contains("frame counter"),
            comparison == LagComparison::Full
        );
        assert_omits(&report, &payloads);
        let mut same_position = row;
        same_position.x = 54128;
        assert_eq!(
            lag_difference(47, &record, &same_position, request.lag_comparison)
                .unwrap()
                .is_none(),
            comparison == LagComparison::Positions
        );
    }
}

#[test]
fn movie_seed_comparisons_report_room_status_and_optional_range_locations() {
    use super::movie_report::{SeedFrame, SeedRoom, seed_comparison};
    use std::collections::VecDeque;

    let seed = room_seed(17, 0xadbe, 10);
    let mut capture = vec![0; 0x1000];
    capture[0x40..0x42].copy_from_slice(&[0xb2, 0xa1]);
    capture[0x079b..0x079d].copy_from_slice(&0xadbe_u16.to_le_bytes());
    let mut earlier = capture.clone().into_boxed_slice();
    earlier[0x40..0x42].copy_from_slice(&[0xd4, 0xc3]);
    earlier[0x079b..0x079d].copy_from_slice(&[0xfa, 0xce]);
    let mut later = earlier.clone();
    later[0x12] = 1;
    let history = VecDeque::from([earlier, later]);

    for style in [SeedReport::Summary, SeedReport::Ranges] {
        let mut command = args(&["rom", "inputs", "--seeds", "rooms.toml", "captures"]);
        if style == SeedReport::Ranges {
            command.push("--ranges".to_owned());
        }
        let request = MovieRequest::parse(&command).unwrap();
        assert!(request.seeds.is_some());
        let (matched, report) = seed_comparison(
            &seed,
            SeedFrame {
                frame: 14,
                history: &history,
            },
            &capture,
            request.seed_report,
        )
        .unwrap();
        assert_eq!(matched, SeedRoom::Different);
        let seed_line = report
            .lines()
            .find(|line| line.starts_with("seed"))
            .unwrap();
        let mut words = seed_line.split_whitespace();
        assert_eq!(words.next(), Some("seed"));
        assert_eq!(words.next(), Some("17"));
        assert!(seed_line.contains("10:"));
        assert!(seed_line.contains("room DIFFERS"));
        assert!(seed_line.contains("differing 4"));
        assert!(seed_line.contains("+2"));
        assert_eq!(report.contains("[4, 5]"), style == SeedReport::Ranges);
        assert_eq!(report.contains("2 ranges"), style == SeedReport::Ranges);
        assert_eq!(
            report.contains("00040-00041 2 bytes"),
            style == SeedReport::Ranges
        );
        assert_eq!(
            report.contains("0079B-0079C 2 bytes"),
            style == SeedReport::Ranges
        );
        assert_omits(
            &report,
            &["adbe", "cefa", "b2, a1", "d4, c3", "be, ad", "fa, ce"],
        );
    }
}

fn assert_omits(text: &str, payloads: &[&str]) {
    let folded = text.to_ascii_lowercase();
    for payload in payloads {
        assert!(!folded.contains(payload));
    }
}

#[test]
fn derived_seed_write_comparison_reports_offset_and_status_without_words() {
    use super::{SeedWrite, seed_write_report};
    use crate::lsnes::WramWord;

    let word = WramWord {
        offset: 2,
        value: 0xface,
    };
    let plain = [0, 0, 0x1d, 0xb0];
    for (derived, expected) in [
        ([0, 0, 0xce, 0xfa], SeedWrite::Kept),
        ([0, 0, 0x6a, 0xd2], SeedWrite::Kept),
        (plain, SeedWrite::Lost),
    ] {
        let (kept, report) = seed_write_report(word, &plain, &derived);
        assert_eq!(kept, expected);
        assert!(report.contains("$00002"));
        assert_eq!(report.contains("LOST"), expected == SeedWrite::Lost);
        assert_omits(&report, &["face", "b01d", "d26a"]);
    }
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_lag_and_seed_callbacks_match_the_rust_readers() {
    use crate::lsnes::protocol_tests::Sandbox;
    use crate::record::room_seeds::RoomSeeds;

    for mode in [None, Some("room"), Some("form")] {
        let sandbox = Sandbox::new();
        let path = sandbox.path().join("lag.bin");
        let output = sandbox.run_lua(("../../tools/lsnes_lag_log.lua", "lag"), &[], |command| {
            let _ = command.env("SM_LSNES_LOG", &path);
            lag_seed_mode(command, sandbox.path(), mode);
        });
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let bytes = std::fs::read(&path).unwrap();
        let log = lag_log::parse(&bytes).unwrap();
        assert_eq!(
            log,
            [
                LagFrame {
                    frame_counter: 1,
                    nmi_counter: 11,
                    input: FrameInput::Unread,
                    game_state: 7,
                    room: 0xDD58,
                    x: 21,
                    y: 31
                },
                LagFrame {
                    frame_counter: 2,
                    nmi_counter: 12,
                    input: FrameInput::Read,
                    game_state: 8,
                    room: 0xDD58,
                    x: 22,
                    y: 32
                },
                LagFrame {
                    frame_counter: 3,
                    nmi_counter: 13,
                    input: FrameInput::Unread,
                    game_state: 8,
                    room: 0xDD58,
                    x: 23,
                    y: 33
                },
                LagFrame {
                    frame_counter: 4,
                    nmi_counter: 14,
                    input: FrameInput::Read,
                    game_state: 8,
                    room: 0x1234,
                    x: 24,
                    y: 34
                },
            ]
        );
        let table = sandbox.path().join("rooms.toml");
        let expected_frames: &[u64] = match mode {
            None => {
                assert!(!table.exists());
                continue;
            }
            Some("form") => &[2, 3],
            Some(_) => &[2],
        };
        let seeds = RoomSeeds::read_for(&table, sandbox.path()).unwrap();
        assert_eq!(seeds.seed.len(), expected_frames.len());
        for (index, (seed, &frame)) in seeds.seed.iter().zip(expected_frames).enumerate() {
            let ordinal = u32::try_from(index + 1).unwrap();
            assert_eq!(seed.room_index, ordinal);
            assert_eq!(seed.room, Room(0xDD58));
            assert_eq!(seed.movie_frame, frame);
            assert_eq!(seed.nmi, Some(u16::try_from(frame).unwrap()));
            let wram = crate::seed::capture_wram(sandbox.path(), ordinal).unwrap();
            assert_eq!(wram.len(), 0x20000);
            assert!(wram.iter().all(|&byte| byte == 1));
            check_lag_seed_memories(sandbox.path(), ordinal);
        }
    }
}

fn lag_seed_mode(command: &mut std::process::Command, directory: &Path, mode: Option<&str>) {
    if let Some(selection) = mode {
        let _ = command
            .env("SM_LSNES_SEEDS", directory)
            .env("SM_LSNES_MB_PHASE_SEEDS", selection);
    }
}

fn check_lag_seed_memories(directory: &Path, index: u32) {
    for (region, size, fill) in [
        ("vram", 0x10000, 2),
        ("cgram", 0x200, 3),
        ("oam", 0x220, 4),
        ("sram", 0x2000, 5),
        ("apuram", 0x10000, 6),
    ] {
        let sample = directory.join(format!("{index:04}-DD58-{region}.bin"));
        assert_eq!(std::fs::read(sample).unwrap(), vec![fill; size]);
    }
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_rejects_retired_and_unknown_seed_modes_before_opening_the_log() {
    use crate::lsnes::protocol_tests::Sandbox;

    for mode in ["0", "1", "phase"] {
        let sandbox = Sandbox::new();
        let path = sandbox.path().join("lag.bin");
        let output = sandbox.run_lua(("../../tools/lsnes_lag_log.lua", "lag"), &[], |command| {
            let _ = command
                .env("SM_LSNES_LOG", &path)
                .env("SM_LSNES_MB_PHASE_SEEDS", mode);
        });
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("must be room or form"));
        assert!(!path.exists());
    }
}

#[test]
fn a_ladder_refuses_retired_or_registers_only_records() {
    use crate::ladder::Ladder;
    use crate::lsnes::protocol_tests::Sandbox;

    let sandbox = Sandbox::new();
    let mut ladder = Ladder::open(sandbox.path(), Path::new("pads")).unwrap();
    let state = sandbox.path().join("state");
    std::fs::write(&state, []).unwrap();
    let mut record = vec![0; 0x3_244b];
    record[..4].copy_from_slice(b"OHR2");
    record[4] = 1;
    record[9] = b'S';
    record[14] = b'N';
    record[19] = b'S';
    record[41] = b'N';
    record[42] = b'F';
    ladder.add(10, &record, &state).unwrap();
    ladder.add(20, &record, &state).unwrap();
    assert_eq!(ladder.resume_path(10), Ok(ladder.state_path(10)));

    record[..4].copy_from_slice(b"OHR1");
    std::fs::write(ladder.record_path(10), &record).unwrap();
    let error = ladder.resume_path(10).unwrap_err();
    assert!(error.contains("manifest lists"));
    ladder.add(10, &record, &state).unwrap();
    let validation_error = super::check_rung(&[], &[], &ladder, 10..20).unwrap_err();
    assert!(validation_error.starts_with("rung 10's record: no header"));

    record[..4].copy_from_slice(b"OHR2");
    ladder.add(10, &record, &state).unwrap();
    record[42] = b'R';
    ladder.add(20, &record[..43], &state).unwrap();
    assert_eq!(
        super::check_rung(&[], &[], &ladder, 10..20),
        Err("rung 20's record: 43 bytes, short of the memories".into())
    );
}

#[test]
fn command_failures_return_to_the_caller() {
    assert_eq!(super::main(&args(&["trace"])), 2);
    assert_eq!(super::main(&args(&["ladder-rung"])), 2);
    assert_eq!(super::main(&args(&["derive-seed"])), 2);
    assert_eq!(super::main(&args(&["measure"])), 2);
    assert_eq!(super::main(&args(&["unknown"])), 2);
}

#[test]
fn a_single_pin_failure_keeps_its_distinct_exit_status() {
    use crate::corpus::{InputPin, RowError};
    for (pin, status) in [
        (InputPin::Pads, 65),
        (InputPin::Seed, 66),
        (InputPin::SeedWords, 67),
    ] {
        let mut totals = super::CorpusTotals::default();
        totals.failure("test", &RowError::Pin(pin)).unwrap();
        assert_eq!(totals.finish(), Ok(status));
    }
}

#[test]
fn missing_words_and_empty_seed_histories_are_errors() {
    use super::movie_report::{SeedFrame, seed_comparison};
    use std::collections::VecDeque;
    assert!(super::word(&[0], 0).is_err());
    assert!(super::word(&[0, 0], usize::MAX).is_err());
    let seed = room_seed(1, 1, 1);
    let observed = SeedFrame {
        frame: 0,
        history: &VecDeque::new(),
    };
    assert!(seed_comparison(&seed, observed, &[], SeedReport::Summary).is_err());
}
