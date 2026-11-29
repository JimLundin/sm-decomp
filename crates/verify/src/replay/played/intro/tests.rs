fn diagnostic(args: std::fmt::Arguments<'_>) {
    use std::io::Write as _;
    writeln!(std::io::stdout().lock(), "{args}").unwrap();
}

/// The intro's last pages from inside page 4's turn to the row's last cut: every cut holds,
/// as the reviewed run in scenarios/replay/played.toml says.
#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_intros_last_pages_played_alone() {
    let path = |name| std::env::var_os(name).unwrap().into();
    let sources = crate::replay::Sources {
        cache: path("SM_CACHE"),
        rom: path("SM_ROM"),
        lock: path("SM_LOCK"),
        ..Default::default()
    };
    let report = super::super::play(&sources, "any-intro-6012", 1, 1499).unwrap();
    diagnostic(format_args!(
        "PLAYED_ALONE row={} start={} held={} stop={:?}",
        report.row, report.start, report.held, report.stop
    ));
    assert_eq!((report.held, report.stop), (1498, super::Stop::End));
}

/// The intro's opening and page 1 from the intro's first frame to page 1's wait: every cut
/// holds, as the reviewed run in scenarios/replay/played.toml says.
#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_intros_opening_played_alone() {
    let path = |name| std::env::var_os(name).unwrap().into();
    let sources = crate::replay::Sources {
        cache: path("SM_CACHE"),
        rom: path("SM_ROM"),
        lock: path("SM_LOCK"),
        ..Default::default()
    };
    let report = super::super::play(&sources, "any-intro-0568", 0, 1650).unwrap();
    diagnostic(format_args!(
        "PLAYED_ALONE row={} start={} held={} stop={:?}",
        report.row, report.start, report.held, report.stop
    ));
    assert_eq!((report.held, report.stop), (1650, super::Stop::End));
}
