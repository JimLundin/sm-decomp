fn diagnostic(args: std::fmt::Arguments<'_>) {
    use std::io::Write as _;
    writeln!(std::io::stdout().lock(), "{args}").unwrap();
}

/// The flight to Ceres from its first frame to the row's last cut.
#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_flight_to_ceres_played_alone() {
    let path = |name| std::env::var_os(name).unwrap().into();
    let sources = crate::replay::Sources {
        cache: path("SM_CACHE"),
        rom: path("SM_ROM"),
        lock: path("SM_LOCK"),
        ..Default::default()
    };
    let report = super::super::play(&sources, "any-fly-to-ceres", 0, 802).unwrap();
    assert_eq!(report.stop, super::Stop::End);
    assert_eq!(report.held, 802);
    for start in 1..32 {
        let resumed = super::super::play(&sources, "any-fly-to-ceres", start, 32).unwrap();
        assert_eq!(resumed.held, 32 - start, "flight setup seed {start}");
        assert_eq!(resumed.stop, super::Stop::End, "flight setup seed {start}");
    }
    let room_one = super::super::play(&sources, "any-fly-to-ceres", 0, 1437).unwrap();
    assert_eq!(room_one.held, 1437);
    assert_eq!(room_one.stop, super::Stop::End);

    diagnostic(format_args!(
        "PLAYED_ALONE row={} start={} held={} stop={:?}",
        report.row, report.start, report.held, report.stop
    ));
}
