use super::lag_log::{self, FrameInput, LagFrame};
use super::requests::{
    CorpusRequest, LadderCut, LagComparison, MovieRequest, MovieTrace, MovieWatch, RequestError,
    SeedPaths, SeedReport,
};
use super::{MovieSaves, MovieStep, NativeSeeds, RoomSeed, movie};
use crate::lsnes::protocol_tests::Setting;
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

fn lag_log_bytes(records: &[LagFrame]) -> Vec<u8> {
    b"SMLAGLOG"
        .iter()
        .copied()
        .chain(2u16.to_le_bytes())
        .chain(
            records
                .iter()
                .zip(1u32..)
                .flat_map(|(record, frame)| lag_record_bytes(record, frame)),
        )
        .collect()
}

fn lag_record_bytes(record: &LagFrame, frame: u32) -> Vec<u8> {
    let tag = match record.input {
        FrameInput::Read => b"RD",
        FrameInput::Unread => b"LG",
    };
    [
        frame.to_le_bytes().as_slice(),
        &record.frame_counter.to_le_bytes(),
        &record.nmi_counter.to_le_bytes(),
        tag,
        &record.game_state.to_le_bytes(),
        &record.room.to_le_bytes(),
        &record.x.to_le_bytes(),
        &record.y.to_le_bytes(),
    ]
    .concat()
}

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

#[test]
fn malformed_trace_bounds_fall_back_to_the_first_frame() {
    assert_eq!(super::trace_frame("17"), 17);
    assert_eq!(super::trace_frame("NaN"), super::FIRST_TRACE_FRAME);
}

const MOVIE_ARGUMENTS: [&str; 32] = [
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
];

#[test]
fn movie_options_parse_without_opening_paths() {
    let request = MovieRequest::parse(&args(&MOVIE_ARGUMENTS)).unwrap();
    assert_eq!(request.frames, Some(100));
    assert_eq!(
        request.start,
        super::requests::MovieStart::Saved {
            state: PathBuf::from("missing.state"),
            frame: 40
        }
    );
    assert_eq!(request.watch, Some(MovieWatch { from: 10, every: 5 }));
    assert_eq!(
        request.trace,
        Some(MovieTrace {
            frames: 20..=25,
            pcs: Vec::from([0x80_8000, 0x81_8001]),
        })
    );
    assert_eq!(
        request.cutting,
        Some(LadderCut {
            every: 30,
            directory: PathBuf::from("ladder"),
        })
    );
    assert_eq!(request.native.len(), 1);
    assert_eq!(request.capture, crate::lsnes::Capture::Registers);
    assert_eq!(request.lag_comparison, LagComparison::Positions);
    assert_eq!(request.seed_report, SeedReport::Ranges);
    assert_eq!(request.streams, Some(crate::Streams::PpuAndApuLog));
}

const REPEATED_OPTIONS: [&str; 26] = [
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
];

#[test]
fn movie_repeated_options_keep_last_values_and_accumulate_native_lists() {
    let request = MovieRequest::parse(&args(&REPEATED_OPTIONS)).unwrap();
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
        Some(SeedPaths {
            table: PathBuf::from("two.toml"),
            directory: PathBuf::from("two"),
        })
    );
    assert_eq!(request.native.len(), 2);
    assert_eq!(request.streams, Some(crate::Streams::PpuAndApuLog));
}

#[test]
fn superseded_missing_input_is_replaced_by_the_effective_input() -> Result<(), String> {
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
    let SeedPaths {
        table,
        directory: destination,
    } = request.seeds.unwrap();
    assert_eq!(table, effective);
    assert_eq!(destination, PathBuf::from("used"));
    if missing.exists() {
        Err("superseded input unexpectedly exists")
    } else {
        Ok(())
    }?;
    assert_eq!(super::room_seeds(&table, &destination).unwrap().len(), 1);
    std::fs::remove_file(effective).unwrap();
    std::fs::remove_dir(directory).unwrap();
    Ok(())
}

#[test]
fn movie_missing_and_malformed_operands_return_errors() -> Result<(), String> {
    let tail_cases = [
        "--frames",
        "--frames no",
        "--seeds table",
        "--native-seeds table",
        "--from state",
        "--from state no",
        "--initial-movie",
        "--ladder 0 dir",
        "--ladder 1",
        "--from-ladder",
        "--watch 1",
        "--trace 1 2",
        "--trace 1 2 no",
        "--trace 1 2 ffffff,1000000",
        "--trace 1 2 90::0000",
        "--trace 1 2 $90:0000",
        "--lag-log",
        "--unknown",
    ];
    for tail in tail_cases {
        let values: Vec<String> = ["rom", "pads"]
            .into_iter()
            .chain(tail.split_whitespace())
            .map(str::to_owned)
            .collect();
        let error = MovieRequest::parse(&values)
            .err()
            .ok_or_else(|| format!("accepted malformed movie options {tail:?}"))?;
        match error {
            RequestError::Invalid(_) => Ok(()),
            RequestError::Compatibility | RequestError::Shard => {
                Err(format!("expected Invalid for {tail:?}, got {error:?}"))
            }
        }?;
    }
    Ok(())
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
    let [rom, inputs, initial_movie, initial_path] = opts;
    let resume = [
        rom,
        inputs,
        initial_movie,
        initial_path,
        "--from",
        "start.lss",
        "100",
    ];
    assert_eq!(movie(&args(&resume)), Err(RequestError::Compatibility));
    let options = [
        rom,
        inputs,
        initial_movie,
        initial_path,
        "--native-seeds",
        "native.toml",
        "native",
        "--from-ladder",
        "ladder",
    ];
    assert_eq!(movie(&args(&options)), Err(RequestError::Compatibility));
}

#[test]
fn movie_from_ladder_without_native_seeds_is_rejected_before_acquisition() {
    assert_eq!(
        movie(&args(&[
            "missing.rom",
            "missing.inputs",
            "--from-ladder",
            "dir"
        ])),
        Err(RequestError::Compatibility)
    );
}

#[test]
fn corpus_options_parse_without_acquiring_outputs() -> Result<(), String> {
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
    for row in [1, 4] {
        if request.shard.has_sample(row) {
            Ok(())
        } else {
            Err(format!("shard 1/3 omitted row {row}"))
        }?;
    }
    if request.shard.has_sample(2) {
        Err("shard 1/3 included row 2")
    } else {
        Ok(())
    }?;
    assert_eq!(request.watched, [0x1234, 0xabcd]);
    assert_eq!(request.watched_pcs, [0x80_8000, 0x81_8000, 0x00_80aa]);
    Ok(())
}

#[test]
fn corpus_repeated_options_keep_the_last_selection_and_accumulate_watches() -> Result<(), String> {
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
    for row in [0, 3] {
        if request.shard.has_sample(row) {
            Ok(())
        } else {
            Err(format!("last shard 0/3 omitted row {row}"))
        }?;
    }
    Ok(())
}

#[test]
fn corpus_invalid_shards_are_rejected_before_running_rows() -> Result<(), String> {
    for shard in ["0/0", "1/0", "1/1", "3/2", "-1/2", "0/no", "0/2/3"] {
        let error = CorpusRequest::parse(&args(&["rom", "lock", "data", "--shard", shard]))
            .err()
            .ok_or_else(|| format!("accepted malformed shard {shard:?}"))?;
        assert_eq!(error, RequestError::Shard, "shard {shard:?}");
    }
    let request = CorpusRequest::parse(&args(&["rom", "lock", "data", "--shard", "0/1"])).unwrap();
    if request.shard.has_sample(usize::MAX) {
        Ok(())
    } else {
        Err("shard 0/1 omitted usize::MAX".to_owned())
    }
}

#[test]
fn corpus_missing_operands_and_compatibility_are_rejected() -> Result<(), String> {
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
        let _ = CorpusRequest::parse(&args(&["rom", "lock", "data", option]))
            .err()
            .ok_or_else(|| format!("accepted {option} without an operand"))?;
    }
    let tail_cases = [
        "--watch-words $1ffff",
        "--watch-pcs $1000000",
        "--watch-pcs 90::0000",
        "--watch-pcs $$01:0000",
        "--cache dir --no-memories",
    ];
    for tail in tail_cases {
        let values: Vec<String> = ["rom", "lock", "data"]
            .into_iter()
            .chain(tail.split_whitespace())
            .map(str::to_owned)
            .collect();
        let _ = CorpusRequest::parse(&values)
            .err()
            .ok_or_else(|| format!("accepted malformed corpus options {tail:?}"))?;
    }
    Ok(())
}

const LAG_TRANSITION_FRAMES: [LagFrame; 2] = [
    LagFrame {
        frame_counter: 1,
        nmi_counter: 2,
        input: FrameInput::Unread,
        game_state: 4,
        room: 5,
        x: 6,
        y: 7,
    },
    LagFrame {
        frame_counter: 8,
        nmi_counter: 9,
        input: FrameInput::Read,
        game_state: 11,
        room: 12,
        x: 13,
        y: 14,
    },
];

#[test]
fn a_lag_log_reads_a_record_a_movie_frame() {
    let log = lag_log::parse(&lag_log_bytes(&LAG_TRANSITION_FRAMES)).unwrap();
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

const VALID_LOG_FRAMES: [LagFrame; 2] = [
    LagFrame {
        frame_counter: 41267,
        nmi_counter: 0,
        input: FrameInput::Read,
        game_state: 0,
        room: 0,
        x: 0,
        y: 0,
    },
    LagFrame {
        frame_counter: 0,
        nmi_counter: 0,
        input: FrameInput::Read,
        game_state: 0,
        room: 0,
        x: 0,
        y: 0,
    },
];

#[test]
fn a_lag_log_of_another_version_order_or_length_is_refused_without_its_contents() {
    const VERSION: usize = 8;
    const FIRST_FRAME: usize = 10;
    const INPUT_TAG: usize = 18;
    let good = lag_log_bytes(&VALID_LOG_FRAMES);
    let version = crate::with_byte(&good, VERSION, 1).expect("version low byte");
    let order = crate::with_byte(&good, FIRST_FRAME, 7).expect("movie frame low byte");
    let lag = crate::with_byte(&good, INPUT_TAG, 2).expect("input tag low byte");
    let (_, short) = good.split_last().unwrap();
    let mut surplus = good.clone();
    surplus.push(0);
    let mut retired_tags = good.clone();
    retired_tags
        .get_mut(INPUT_TAG..INPUT_TAG + 2)
        .expect("input tag")
        .copy_from_slice(&[1, 0]);
    let (_, bad_magic) = good.split_first().unwrap();
    let header = good.first_chunk::<10>().unwrap();
    for (bytes, expected) in [
        (bad_magic, "not an lsnes lag log"),
        (version.as_slice(), "lag log version 1, this oracle reads 2"),
        (order.as_slice(), "record 1: not movie frame 1"),
        (lag.as_slice(), "record 1: unknown input tag"),
        (retired_tags.as_slice(), "record 1: unknown input tag"),
        (short, "17 bytes after the last whole record"),
        (surplus.as_slice(), "1 bytes after the last whole record"),
        (b"SMLAGLOG\x02".as_slice(), "no version"),
        (header.as_slice(), "no frames"),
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
    let saves = MovieSaves {
        native: Vec::from([NativeSeeds {
            seeds: Vec::from([room_seed(1, 1, 41)]),
            directory: PathBuf::from("native"),
        }]),
        cutting: None,
        pending: None,
    };
    let due: Vec<u64> = [40, 0, 41]
        .into_iter()
        .filter(|&number| saves.due(hundred_frame_step(number)))
        .collect();
    assert_eq!(due, [40]);
}

const fn hundred_frame_step(number: u64) -> MovieStep {
    MovieStep {
        number,
        frames: 100,
    }
}

const LAG_COMPARISON_FRAME: LagFrame = LagFrame {
    frame_counter: 49712,
    nmi_counter: 0,
    input: FrameInput::Unread,
    game_state: 0,
    room: 0,
    x: 31805,
    y: 0,
};

fn write(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes
        .get_mut(at..at.strict_add(value.len()))
        .expect("the written bytes fit the memory")
        .copy_from_slice(value);
}

fn lag_record() -> crate::record::FrameRecord {
    let mut wram = Box::new([0; 0x1000]);
    write(wram.as_mut_slice(), 0x05b6, &41267_u16.to_le_bytes());
    write(wram.as_mut_slice(), 0x0af6, &54128_u16.to_le_bytes());
    crate::record::FrameRecord {
        wram,
        wait_entry: Some(crate::Beam { v: 283, h: 1179 }),
        ..crate::record::lsnes::blank()
    }
}

#[test]
fn movie_lag_log_and_positions_only_report_the_compared_fields() -> Result<(), String> {
    use super::movie_report::lag_difference;

    let record = lag_record();
    let rows = lag_log::parse(&lag_log_bytes(&[LAG_COMPARISON_FRAME])).unwrap();
    let row = rows
        .first()
        .copied()
        .expect("the lag log holds the compared frame");
    let payloads = ["41267", "54128", "49712", "31805", "283", "1179"];

    for comparison in [LagComparison::Full, LagComparison::Positions] {
        let mut command = args(&["rom", "inputs", "--lag-log", "lag.log"]);
        if comparison == LagComparison::Positions {
            command.push("--positions-only".to_owned());
        }
        let request = MovieRequest::parse(&command).unwrap();
        let _ = request.lag_log.ok_or("movie options lost the lag log")?;
        let report = lag_difference(47, &record, &row, request.lag_comparison)
            .unwrap()
            .unwrap();
        contains_text(&report, "frame 47")?;
        contains_text(&report, "Samus X")?;
        assert_eq!(
            report.contains("frame counter"),
            comparison == LagComparison::Full
        );
        omits_payloads(&report, &payloads)?;
        let same_position = LagFrame { x: 54128, ..row };
        assert_eq!(
            lag_difference(47, &record, &same_position, request.lag_comparison)
                .unwrap()
                .is_none(),
            comparison == LagComparison::Positions
        );
    }
    Ok(())
}

#[test]
fn movie_seed_comparisons_report_room_status_and_optional_range_locations() -> Result<(), String> {
    for style in [SeedReport::Summary, SeedReport::Ranges] {
        let report = seed_report(style)?;
        check_seed_report(&report, style)?;
    }
    Ok(())
}

fn seed_report(style: SeedReport) -> Result<String, String> {
    use super::movie_report::{SeedComparison, SeedFrame, SeedRoom, seed_comparison};
    use std::collections::VecDeque;

    let seed = room_seed(17, 0xadbe, 10);
    let mut capture = Vec::from([0; 0x1000]);
    write(&mut capture, 0x40, &[0xb2, 0xa1]);
    write(&mut capture, 0x079b, &0xadbe_u16.to_le_bytes());
    let mut earlier = capture.clone().into_boxed_slice();
    write(&mut earlier, 0x40, &[0xd4, 0xc3]);
    write(&mut earlier, 0x079b, &[0xfa, 0xce]);
    let mut later = earlier.clone();
    write(&mut later, 0x12, &[1]);
    let history = VecDeque::from([earlier, later]);
    let mut command = args(&["rom", "inputs", "--seeds", "rooms.toml", "captures"]);
    if style == SeedReport::Ranges {
        command.push("--ranges".to_owned());
    }
    let request = MovieRequest::parse(&command).unwrap();
    let _ = request.seeds.ok_or("movie options lost the seed input")?;
    let SeedComparison { room, report } = seed_comparison(
        &seed,
        SeedFrame {
            frame: 14,
            history: &history,
        },
        &capture,
        request.seed_report,
    )
    .unwrap();
    assert_eq!(room, SeedRoom::Different);
    Ok(report)
}

fn check_seed_report(report: &str, style: SeedReport) -> Result<(), String> {
    let seed_line = report
        .lines()
        .find(|line| line.starts_with("seed"))
        .unwrap();
    let mut words = seed_line.split_whitespace();
    assert_eq!(words.next(), Some("seed"));
    assert_eq!(words.next(), Some("17"));
    contains_text(seed_line, "10:")?;
    contains_text(seed_line, "room DIFFERS")?;
    contains_text(seed_line, "differing 4")?;
    contains_text(seed_line, "+2")?;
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
    omits_payloads(
        report,
        &["adbe", "cefa", "b2, a1", "d4, c3", "be, ad", "fa, ce"],
    )
}

fn omits_payloads(text: &str, payloads: &[&str]) -> Result<(), String> {
    let folded = text.to_ascii_lowercase();
    match payloads.iter().position(|payload| folded.contains(payload)) {
        Some(index) => Err(format!("report exposed payload at index {index}")),
        None => Ok(()),
    }
}

fn contains_text(text: &str, expected: &str) -> Result<(), String> {
    if text.contains(expected) {
        Ok(())
    } else {
        Err(format!("expected text to contain {expected:?}"))
    }
}

#[test]
fn derived_seed_write_comparison_reports_offset_and_status_without_words() -> Result<(), String> {
    use super::SeedWrite;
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
        let kept = SeedWrite::compare(word, &plain, &derived);
        let report = kept.report(word);
        assert_eq!(kept, expected);
        contains_text(&report, "$00002")?;
        assert_eq!(report.contains("LOST"), expected == SeedWrite::Lost);
        omits_payloads(&report, &["face", "b01d", "d26a"])?;
    }
    Ok(())
}

const LUA_LAG_FRAMES: [LagFrame; 4] = [
    LagFrame {
        frame_counter: 1,
        nmi_counter: 11,
        input: FrameInput::Unread,
        game_state: 7,
        room: 0xDD58,
        x: 21,
        y: 31,
    },
    LagFrame {
        frame_counter: 2,
        nmi_counter: 12,
        input: FrameInput::Read,
        game_state: 8,
        room: 0xDD58,
        x: 22,
        y: 32,
    },
    LagFrame {
        frame_counter: 3,
        nmi_counter: 13,
        input: FrameInput::Unread,
        game_state: 8,
        room: 0xDD58,
        x: 23,
        y: 33,
    },
    LagFrame {
        frame_counter: 4,
        nmi_counter: 14,
        input: FrameInput::Read,
        game_state: 8,
        room: 0x1234,
        x: 24,
        y: 34,
    },
];

fn lag_scenario() -> crate::lsnes::protocol_tests::LuaScenario {
    crate::lsnes::protocol_tests::LuaScenario::new("../../tools/lsnes_lag_log.lua", "lag")
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_lag_and_seed_callbacks_match_the_rust_readers() -> Result<(), String> {
    use crate::lsnes::protocol_tests::Sandbox;

    for mode in [None, Some("room"), Some("form")] {
        let sandbox = Sandbox::new();
        let path = sandbox.path().join("lag.bin");
        let settings = Vec::from_iter(
            std::iter::once(Setting::new("SM_LSNES_LOG", path.as_os_str()))
                .chain(lag_seed_mode(sandbox.path(), mode)),
        );
        let output = sandbox.run_lua(&lag_scenario(), &[], &settings);
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).into_owned())
        }?;
        let bytes = std::fs::read(&path).unwrap();
        let log = lag_log::parse(&bytes).unwrap();
        assert_eq!(log, LUA_LAG_FRAMES);
        match mode {
            None => check_no_seeds(sandbox.path()),
            Some("form") => check_lag_seeds(sandbox.path(), &[lag_seed(1, 2), lag_seed(2, 3)]),
            Some(_) => check_lag_seeds(sandbox.path(), &[lag_seed(1, 2)]),
        }?;
    }
    Ok(())
}

fn check_no_seeds(directory: &Path) -> Result<(), String> {
    if directory.join("rooms.toml").exists() {
        Err("Lua wrote a seed table with no seed mode".to_owned())
    } else {
        Ok(())
    }
}

fn lag_seed(room_index: u32, frame: u16) -> RoomSeed {
    RoomSeed {
        room_index,
        room: Room(0xDD58),
        movie_frame: u64::from(frame),
        nmi: Some(frame),
    }
}

fn check_lag_seeds(directory: &Path, expected: &[RoomSeed]) -> Result<(), String> {
    use crate::record::room_seeds::RoomSeeds;

    let seeds = RoomSeeds::read_for(&directory.join("rooms.toml"), directory).unwrap();
    assert_eq!(seeds.seed, expected, "Lua seed records");
    for seed in expected {
        let ordinal = seed.room_index;
        let wram = crate::seed::capture_wram(directory, ordinal).unwrap();
        check_fill(
            ordinal,
            "wram",
            &wram,
            Fill {
                size: 0x20000,
                byte: 1,
            },
        )?;
        check_seed_memories(directory, ordinal)?;
    }
    Ok(())
}

fn lag_seed_mode(directory: &Path, mode: Option<&str>) -> Vec<Setting> {
    match mode {
        Some(selection) => Vec::from([
            Setting::new("SM_LSNES_SEEDS", directory.as_os_str()),
            Setting::new("SM_LSNES_MB_PHASE_SEEDS", std::ffi::OsStr::new(selection)),
        ]),
        None => Vec::new(),
    }
}

#[derive(Clone, Copy)]
struct Fill {
    size: usize,
    byte: u8,
}

fn check_fill(index: u32, region: &str, bytes: &[u8], expected: Fill) -> Result<(), String> {
    assert_eq!(
        bytes.len(),
        expected.size,
        "Lua seed {index} {region} length"
    );
    match bytes.iter().position(|&byte| byte != expected.byte) {
        Some(offset) => Err(format!(
            "Lua seed {index} {region} differs at offset {offset}"
        )),
        None => Ok(()),
    }
}

struct MemorySample {
    region: &'static str,
    expected: Fill,
}

const MEMORY_SAMPLES: &[MemorySample] = &[
    MemorySample {
        region: "vram",
        expected: Fill {
            size: 0x10000,
            byte: 2,
        },
    },
    MemorySample {
        region: "cgram",
        expected: Fill {
            size: 0x200,
            byte: 3,
        },
    },
    MemorySample {
        region: "oam",
        expected: Fill {
            size: 0x220,
            byte: 4,
        },
    },
    MemorySample {
        region: "sram",
        expected: Fill {
            size: 0x2000,
            byte: 5,
        },
    },
    MemorySample {
        region: "apuram",
        expected: Fill {
            size: 0x10000,
            byte: 6,
        },
    },
];

fn check_seed_memories(directory: &Path, index: u32) -> Result<(), String> {
    for &MemorySample { region, expected } in MEMORY_SAMPLES {
        let sample = directory.join(format!("{index:04}-DD58-{region}.bin"));
        let bytes = std::fs::read(sample).unwrap();
        check_fill(index, region, &bytes, expected)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_rejects_retired_and_unknown_seed_modes_before_opening_the_log() -> Result<(), String> {
    use crate::lsnes::protocol_tests::Sandbox;

    for mode in ["0", "1", "phase"] {
        let sandbox = Sandbox::new();
        let path = sandbox.path().join("lag.bin");
        let output = sandbox.run_lua(
            &lag_scenario(),
            &[],
            &[
                Setting::new("SM_LSNES_LOG", path.as_os_str()),
                Setting::new("SM_LSNES_MB_PHASE_SEEDS", std::ffi::OsStr::new(mode)),
            ],
        );
        if output.status.success() {
            Err(format!("Lua accepted seed mode {mode:?}"))
        } else {
            Ok(())
        }?;
        contains_text(
            &String::from_utf8_lossy(&output.stderr),
            "must be room or form",
        )
        .map_err(|error| format!("seed mode {mode:?}: {error}"))?;
        if path.exists() {
            Err(format!("Lua opened the log for seed mode {mode:?}"))
        } else {
            Ok(())
        }?;
    }
    Ok(())
}

fn ladder_record() -> Vec<u8> {
    let header = [
        b'O', b'H', b'R', b'2', 1, 0, 0, 0, 0, b'S', 0, 0, 0, 0, b'N', 0, 0, 0, 0, b'S',
    ];
    let contents = header
        .into_iter()
        .chain([0; 21])
        .chain(b"NF".iter().copied());
    contents
        .chain(std::iter::repeat_n(0, 0x3_244b - 43))
        .collect()
}

#[test]
fn a_ladder_refuses_retired_or_registers_only_records() -> Result<(), String> {
    use crate::ladder::Ladder;
    use crate::lsnes::protocol_tests::Sandbox;

    let sandbox = Sandbox::new();
    let mut ladder = Ladder::open(sandbox.path(), Path::new("pads")).unwrap();
    let state = sandbox.path().join("state");
    std::fs::write(&state, []).unwrap();
    let mut record = ladder_record();
    ladder.add(10, &record, &state).unwrap();
    ladder.add(20, &record, &state).unwrap();
    assert_eq!(ladder.resume_path(10), Ok(ladder.state_path(10)));
    write(&mut record, 0, b"OHR1");
    std::fs::write(ladder.record_path(10), &record).unwrap();
    let error = ladder.resume_path(10).unwrap_err();
    contains_text(&error, "manifest lists")?;
    ladder.add(10, &record, &state).unwrap();
    let validation_error = super::check_rung(&[], &[], &ladder, 10..20).unwrap_err();
    let _ = validation_error
        .strip_prefix("rung 10's record: no header")
        .ok_or("expected \"rung 10's record: no header\" prefix")?;
    write(&mut record, 0, b"OHR2");
    ladder.add(10, &record, &state).unwrap();
    write(&mut record, 42, b"R");
    ladder
        .add(20, record.get(..43).expect("a short record"), &state)
        .unwrap();
    assert_eq!(
        super::check_rung(&[], &[], &ladder, 10..20),
        Err("rung 20's record: 43 bytes, short of the memories".into())
    );
    Ok(())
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
fn missing_words_and_empty_seed_histories_are_errors() -> Result<(), String> {
    use super::movie_report::{SeedFrame, seed_comparison};
    use std::collections::VecDeque;
    let _ = super::word(&[0], 0)
        .err()
        .ok_or("read a word from a one-byte buffer")?;
    let _ = super::word(&[0, 0], usize::MAX)
        .err()
        .ok_or("read a word at usize::MAX")?;
    let seed = room_seed(1, 1, 1);
    let observed = SeedFrame {
        frame: 0,
        history: &VecDeque::new(),
    };
    let _ = seed_comparison(&seed, observed, &[], SeedReport::Summary)
        .err()
        .ok_or("compared a seed with an empty history")?;
    Ok(())
}
