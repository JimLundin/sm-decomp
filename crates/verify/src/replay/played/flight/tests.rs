mod arrival;
mod picture;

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
    check_station_publication(&sources.rom);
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

    super::super::tests::diagnostic(&format!(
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
    forced_blank: game::state::video::ForcedBlank,
}

fn check_station_publication(rom: &std::path::Path) {
    use game::state::video::{BgMode, Mode7Select, Video};
    use import::rom::Rom;
    use scenes::flight::{Flight, Rules, State, state::Scene};
    use types::Pair;
    const FLIGHT_DISPLAY_TEXT: &str =
        include_str!("../../../../../../scenarios/vectors/screens-flight-display.toml");
    let vectors: DisplayVectors = toml::from_str(FLIGHT_DISPLAY_TEXT).unwrap();
    let case = vectors
        .vector
        .into_iter()
        .find(|case| case.scene_origin.is_some())
        .unwrap();
    let [x, y] = case.scene_origin.expect("scene origin");
    let origin = Pair { x, y };
    let image = Rom::new(std::fs::read(rom).unwrap()).unwrap();
    let assets = crate::replay::cartridge::from_rom(&image).unwrap();
    let imported_scene = assets.scenes.flight.scene;
    let flight_scene = Flight {
        scene: Scene {
            origin,
            ..imported_scene
        },
        rules: Rules::REFERENCE,
        sprite_budget: render::budget::Rules::REFERENCE,
    };
    let mut state = State::begins();
    let mut video = Video::default();
    let report = (0..802)
        .find_map(|_| station_report(&flight_scene, &mut state, &mut video))
        .unwrap();

    assert_eq!([report.origin.x, report.origin.y], case.origin);
    assert_eq!(video.committed.mode7.centre, case.origin);
    assert_eq!(video.committed.mode, BgMode(1));
    assert_eq!(video.committed.mode7.select, Mode7Select(0));
    assert_eq!(video.committed.forced_blank, case.forced_blank);
}

fn station_report(
    flight_scene: &scenes::flight::Flight,
    state: &mut scenes::flight::State,
    video: &mut game::state::video::Video,
) -> Option<scenes::flight::FlightReport> {
    let report = flight_scene
        .step(state, &crate::replay::music_request::READY_IN_SILENCE)
        .unwrap();
    let mut table =
        game::exact::sprites::table::admit(report.sprite_frame.rules(), &video.batch.oam).unwrap();
    game::exact::sprites::table::apply(&mut table, &report.sprite_frame, None).unwrap();
    game::production::played::flight::show(video, &report, &table);
    if report.view == scenes::flight::FlightView::StationTiles {
        Some(report)
    } else {
        None
    }
}

#[test]
fn reused_slot_has_speed_only_while_it_holds_the_rushing_stars() {
    use super::{Drifter, SpritePhase, sprites};

    let wram: [u8; 0x2000] = std::array::from_fn(rushing_stars_byte);
    let rushing = sprites(&wram, SpritePhase::Rushing).unwrap();
    let turned = sprites(&wram, SpritePhase::Turned).unwrap();
    assert_eq!(rushing.stars.unwrap().speed, Some(17));
    assert_eq!(turned.stars, None);
    assert_eq!(
        turned.drifting[Drifter::LargeAsteroids].unwrap().speed,
        None
    );
}

struct SlotWord {
    table: usize,
    value: u16,
}

impl SlotWord {
    fn byte(&self, offset: usize) -> Option<u8> {
        let start = self
            .table
            .saturating_add(super::STARS_SLOT.saturating_mul(2));
        self.value
            .to_le_bytes()
            .get(offset.checked_sub(start)?)
            .copied()
    }
}

fn rushing_stars_byte(offset: usize) -> u8 {
    [
        SlotWord {
            table: super::SPRITE_LIST,
            value: 1,
        },
        SlotWord {
            table: super::SPRITE_SPEED,
            value: 17,
        },
    ]
    .iter()
    .find_map(|word| word.byte(offset))
    .unwrap_or(0)
}
