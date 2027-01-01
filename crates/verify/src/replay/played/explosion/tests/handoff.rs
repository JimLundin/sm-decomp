use super::super::super::{open_rows, read_lock, tests::sources};
use super::super::{DepartureSeed, departure_input, seed};
use super::platform_video;
use crate::replay::departure::ReceivingCut;
use crate::replay::played::rows::Rows;
use game::production::escape_departure::{Output, State};
use game::production::played::departure::{Input, Scene};
use game::production::played::explosion::Cut;
use game::production::{Production, Rules, SceneContent, SceneFrame};
use oracle_record::FrameRecord;
use render::budget::{Cursor, TableSize};
use render::colour_effects::Place;
use scenes::explosion::state::ExplosionStage;

const EFFECT_PLACES: u8 = 9;
const SPRITE_SLOTS: u16 = 112;
const STATION_ENTRY: u64 = 241;
const FLIGHT_SETUP: u64 = 1014;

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
    let boundary = committed_station(&mut live, &mut rows, starting);
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    assert_eq!(live, restored, "completed Station checkpoint");
    compare_first_flight_publication(&mut live, &mut restored, &mut rows, boundary);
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
    let Some(game::ModeState::Escape(State::Departure(run))) = &mut world.mode else {
        panic!("expected the Station departure seed");
    };
    let Scene::Station(station) = &mut run.scene else {
        panic!("expected Station");
    };
    station.model.places.places.resize(
        usize::from(rules.departure.effects.places.get()),
        Place::Free,
    );
    let video = platform_video(&mut world.video).unwrap();
    let sprites = Cursor::start(rules.departure.sprites);
    video.batch.clone_from(&game::state::video::NmiBatch {
        sprites,
        ..video.batch.clone()
    });
    Production::admit_scene_state(world, SceneContent::Departure(Box::new(content)), rules).unwrap()
}

fn committed_station(
    live: &mut Production,
    rows: &mut Rows<'_>,
    mut previous: FrameRecord,
) -> (u64, FrameRecord) {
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
        let Scene::Station(station) = &live.departure().unwrap().scene else {
            panic!("expected Station to commit before Flight at {cut}");
        };
        if station.model.scene.stage == ExplosionStage::Complete {
            assert!(
                station
                    .model
                    .places
                    .places
                    .iter()
                    .any(|place| matches!(place, Place::Running(_)))
            );
            assert_ne!(
                station.model.carried.sprites,
                game::state::video::Oam::default()
            );
            return (cut, current);
        }
        previous = current;
    }
    panic!("Station did not complete");
}

fn compare_first_flight_publication(
    live: &mut Production,
    restored: &mut Production,
    rows: &mut Rows<'_>,
    (boundary, mut previous): (u64, FrameRecord),
) {
    let extra = rows.extra_finished().unwrap();
    for cut in boundary + 1..=FLIGHT_SETUP {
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
        if matches!(input, Input::Scene(Cut::Finished { .. }))
            && matches!(out.escape(), Some(Output::Zebes(_)))
        {
            compare_published_flight(live, restored);
            return;
        }
        assert_eq!(
            live, restored,
            "departure state before publication at {cut}"
        );
        previous = current;
    }
    panic!("expected a finished Flight publication");
}

fn compare_published_flight(live: &Production, restored: &Production) {
    let flight = |run: &Production| {
        let Scene::Flight(state) = &run.departure().unwrap().scene else {
            panic!("expected Flight");
        };
        (state.colours.clone(), state.oam)
    };
    let (live_colours, live_oam) = flight(live);
    let (restored_colours, restored_oam) = flight(restored);
    assert_eq!(
        live_colours.effects.places.len(),
        usize::from(EFFECT_PLACES)
    );
    assert_eq!(live_colours.effects, restored_colours.effects);
    assert_eq!(live_colours.palette, restored_colours.palette);
    assert_eq!(live_oam, restored_oam);
    let video = live.video().unwrap();
    assert_eq!(video.batch.sprites.rules.slots.slots(), SPRITE_SLOTS);
    let memory = &video.memory;
    let restored_memory = &restored.video().unwrap().memory;
    assert_eq!(memory.cgram, restored_memory.cgram);
    assert_eq!(memory.oam, restored_memory.oam);
    assert_eq!(memory.oam, live_oam);
}
