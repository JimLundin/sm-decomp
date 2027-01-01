use super::super::super::{open_rows, read_lock, tests::sources};
use super::super::{DepartureSeed, departure_input, seed};
use super::platform_video;
use crate::replay::departure::ReceivingCut;
use crate::replay::played::rows::Rows;
use game::production::escape_departure::{Output, State};
use game::production::played::departure::{Input, Scene};
use game::production::played::explosion::Cut;
use game::production::{Production, Rules, SceneContent, SceneFrame};
use game::state::video::Oam;
use oracle_record::FrameRecord;
use render::budget::{Cursor, TableSize};
use render::colour_effects::Place;
use scenes::explosion::state::ExplosionStage;

const EFFECT_PLACES: u8 = 9;
const SPRITE_SLOTS: u16 = 112;
const STATION_ENTRY: u64 = 241;
const FLIGHT_SETUP: u64 = 1014;
const SPRITE_LANES: usize = 4;
const HIDDEN_COLUMNS: u8 = 0x55;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shared_cinematic_capacities_survive_station_to_flight_restore() {
    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "chain-any-0011-DF45").unwrap();
    let starting = rows.record(STATION_ENTRY).unwrap();
    let seed = seed(&sources.rom, &starting).unwrap();
    let rules = non_reference_rules();
    let mut live = admit_with_capacities(seed, rules);
    let boundary = committed_station(&mut live, &mut rows, starting).expect("Station committed");
    check_carried_station(&live);
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    assert_eq!(live, restored, "completed Station checkpoint");
    let _ = compare_publication(&mut live, &mut restored, &mut rows, boundary)
        .expect("Flight published a finished cut");
    check_flight(&live);
    check_flight(&restored);
}

fn non_reference_rules() -> Rules {
    use game::production::played::departure;

    let departure = departure::Rules {
        effects: effects::palette::Rules {
            places: core::num::NonZeroU8::new(EFFECT_PLACES).unwrap(),
        },
        sprites: render::budget::Rules {
            slots: TableSize::new(SPRITE_SLOTS).unwrap(),
        },
        ..departure::Rules::REFERENCE
    };
    Rules {
        departure,
        ..Rules::default()
    }
}

fn admit_with_capacities(
    DepartureSeed { mut world, content }: DepartureSeed,
    rules: Rules,
) -> Production {
    let station = station_seed(&mut world).expect("expected the Station departure seed");
    station.model.places.places.resize(
        usize::from(rules.departure.effects.places.get()),
        Place::Free,
    );
    let original =
        game::exact::sprites::table::encode(&station.model.carried.sprites, &Oam::default());
    station.model.carried.show_sprites(
        game::exact::sprites::table::admit(rules.departure.sprites, &original).unwrap(),
    );
    let video = platform_video(&mut world.video).unwrap();
    let sprites = Cursor::start(rules.departure.sprites);
    video.batch.clone_from(&game::state::video::NmiBatch {
        sprites,
        ..video.batch.clone()
    });
    Production::admit_scene_state(world, SceneContent::Departure(Box::new(content)), rules).unwrap()
}

fn station_seed(
    world: &mut game::State<flow::modes::OpeningMusicState>,
) -> Option<&mut game::production::played::explosion::State> {
    let Some(game::ModeState::Escape(escape)) = &mut world.mode else {
        return None;
    };
    let State::Departure(run) = escape.as_mut() else {
        return None;
    };
    let Scene::Station(station) = &mut run.scene else {
        return None;
    };
    Some(station)
}

struct Boundary {
    cut: u64,
    record: FrameRecord,
}

fn committed_station(
    live: &mut Production,
    rows: &mut Rows<'_>,
    mut previous: FrameRecord,
) -> Option<Boundary> {
    let extra = rows.extra_finished().unwrap();
    for cut in STATION_ENTRY + 1..=FLIGHT_SETUP {
        let current = rows.record(cut).unwrap();
        let observed = ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let input = departure_input(live, observed, &extra).unwrap();
        let _ = live.advance(SceneFrame::Departure(&input).into()).unwrap();
        if completed_station(live).is_some() {
            return Some(Boundary {
                cut,
                record: current,
            });
        }
        previous = current;
    }
    None
}

fn completed_station(live: &Production) -> Option<&game::production::played::explosion::State> {
    let Scene::Station(station) = &live.departure()?.scene else {
        return None;
    };
    if station.model.scene.stage != ExplosionStage::Complete {
        return None;
    }
    Some(station)
}

fn check_carried_station(live: &Production) {
    let station = completed_station(live).unwrap();
    assert_eq!(
        station.model.places.places.len(),
        usize::from(EFFECT_PLACES)
    );
    let _ = station
        .model
        .places
        .places
        .iter()
        .find(|place| matches!(place, Place::Running(_)))
        .expect("Station carries a running effect");
    assert_ne!(
        game::exact::sprites::table::encode(&station.model.carried.sprites, &Oam::default()),
        Oam::default(),
        "Station carries OAM"
    );
}

fn compare_publication(
    live: &mut Production,
    restored: &mut Production,
    rows: &mut Rows<'_>,
    Boundary {
        cut: boundary,
        record,
    }: Boundary,
) -> Option<u64> {
    let extra = rows.extra_finished().unwrap();
    let mut previous = record;
    for cut in boundary.saturating_add(1)..=FLIGHT_SETUP {
        let current = rows.record(cut).unwrap();
        let observed = ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let input = departure_input(live, observed, &extra).unwrap();
        let out = live.advance(SceneFrame::Departure(&input).into()).unwrap();
        let resumed = restored
            .advance(SceneFrame::Departure(&input).into())
            .unwrap();
        assert_eq!(out, resumed, "departure output at {cut}");
        assert_eq!(live, restored, "departure state at {cut}");
        if matches!(input, Input::Scene(Cut::Finished { .. }))
            && matches!(out.escape(), Some(Output::Zebes(_)))
        {
            return Some(cut);
        }
        previous = current;
    }
    None
}

fn flight(run: &Production) -> Option<&game::production::played::zebes::State> {
    match &run.departure()?.scene {
        Scene::Flight(state) => Some(state),
        Scene::Station(_) => None,
    }
}

fn check_flight(production: &Production) {
    let state = flight(production).expect("expected Flight");
    assert_eq!(
        state.colours.effects.places.len(),
        usize::from(EFFECT_PLACES)
    );
    let video = production.video().unwrap();
    assert_eq!(video.batch.sprites.rules().slots.slots(), SPRITE_SLOTS);
    assert_eq!(video.memory.oam, state.oam);
    assert_eq!(video.memory.cgram, state.colours.cgram());
    let outside_table = usize::from(SPRITE_SLOTS) / SPRITE_LANES;
    let hidden = state.oam.high.get(outside_table..).unwrap();
    let _ = hidden
        .first()
        .expect("custom budget leaves a physical OAM tail");
    for &slots in hidden {
        assert_eq!(
            slots, HIDDEN_COLUMNS,
            "Flight hid the slots outside its budget"
        );
    }
}
