fn diagnostic(args: std::fmt::Arguments<'_>) {
    use std::io::Write as _;
    writeln!(std::io::stdout().lock(), "{args}").unwrap();
}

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
    an_adjusted_origin_reaches_the_station_tiles(&sources.rom);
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

#[derive(serde::Deserialize)]
struct DisplayVectors {
    vector: Vec<DisplayVector>,
}

#[derive(serde::Deserialize)]
struct DisplayVector {
    scene_origin: Option<[i16; 2]>,
    origin: [i16; 2],
    blank: bool,
}

fn an_adjusted_origin_reaches_the_station_tiles(rom: &std::path::Path) {
    use game::production::played::flight;
    use game::state::video::{BgMode, Mode7Select, Video};
    use import::rom::Rom;
    use scenes::flight::{FlightView, Rules, State, step};
    use types::Pair;
    const NONE_WAITS: sound::MusicReply = sound::MusicReply {
        waiting: false,
        set: None,
        track: sound::MusicHeard::Silence,
    };

    let vectors: DisplayVectors = toml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scenarios/vectors/screens-flight-display.toml"
    )))
    .unwrap();
    let (case, [x, y]) = vectors
        .vector
        .into_iter()
        .find_map(|case| case.scene_origin.map(|origin| (case, origin)))
        .unwrap();
    let image = Rom::new(std::fs::read(rom).unwrap()).unwrap();
    let assets = crate::replay::cartridge::from_rom(&image).unwrap();
    let mut scene = assets.scenes.flight;
    scene.origin = Pair { x, y };
    let mut state = State::begins();
    let mut video = Video::default();
    let report = (0..802)
        .find_map(|_| {
            let report = step(
                &mut state,
                &scene,
                &NONE_WAITS,
                Rules::REFERENCE,
                render::budget::Rules::REFERENCE,
            );
            flight::publish(&mut video, &report).unwrap();
            (report.view == FlightView::StationTiles).then_some(report)
        })
        .unwrap();

    assert_eq!([report.origin.x, report.origin.y], case.origin);
    assert_eq!(video.committed.mode7.centre, case.origin);
    assert_eq!(video.committed.mode, BgMode(1));
    assert_eq!(video.committed.mode7.select, Mode7Select(0));
    assert_eq!(video.committed.forced_blank, case.blank);
}
