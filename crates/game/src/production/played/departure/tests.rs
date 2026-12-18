use crate::production::played::tests;
use session::progress::Supply;
use session::progress::{Pickup, Report, Rules};
use types::WholeEnergy;
use types::supplies::{Ammo, Stock};

#[test]
fn the_tank_request_updates_health_without_adding_energy_to_progress() {
    let mut room = tests::state(Vec::new());
    room.health.energy.whole = WholeEnergy::new(61).unwrap();
    room.health.energy.fraction = 0x8000;
    room.progress.inventory.supplies.ammunition[Ammo::Missiles] = Stock {
        count: 3,
        capacity: 5,
    };
    let health = room.health;
    let mut expected = room.progress.clone();
    let capacity = WholeEnergy::new(199).unwrap();
    expected.inventory.supplies.energy_capacity = capacity;
    let rules = Rules::reference();
    room.record_progress(
        &rules,
        &[Report::Taken {
            pickup: Pickup::Tank {
                supply: Supply::Energy,
                amount: 100,
            },
            location: None,
        }],
    )
    .unwrap();
    assert_eq!(room.progress, expected);
    assert_eq!(room.health, health.refilled(capacity));
}

#[test]
fn checkpoint_restores_tank_progress_and_asks_for_the_next_fill() {
    use crate::production::{
        Bus, Content, Production, ProductionContent, ProductionOutputs, ProductionRules, Selection,
        System,
    };
    let rules = crate::production::Rules {
        progress: Rules::reference(),
        ..crate::production::Rules::default()
    };
    let mut first = Production::admit_world(
        crate::State {
            progress: Some(session::progress::Progress::default()),
            ..crate::State::default()
        },
        Selection::from_fn(|system| system == System::Progress),
        Content::default(),
        rules.clone(),
    )
    .unwrap();
    let pickup = [Report::Taken {
        pickup: Pickup::Tank {
            supply: Supply::Energy,
            amount: 100,
        },
        location: None,
    }];
    let first_output = first.advance(pickup.as_slice().into()).unwrap();
    let checkpoint = first.save().unwrap();
    let mut restored = Production::restore(
        &checkpoint,
        ProductionContent::Systems(Box::default()),
        ProductionRules::Systems(Box::new(rules)),
    )
    .unwrap();
    assert_eq!(restored.world(), first.world());
    let fill = |energy| {
        ProductionOutputs::Systems(Box::new(Bus {
            progress: Some(session::progress::Asked::FillEnergy(
                WholeEnergy::new(energy).unwrap(),
            )),
            ..Bus::default()
        }))
    };
    assert_eq!(first_output, fill(199));
    assert_eq!(
        restored.advance(pickup.as_slice().into()).unwrap(),
        fill(299)
    );
}

#[test]
fn completed_station_and_restored_flight_refill_from_carried_progress() {
    use super::{
        Carry, DepartureState, Room, Rules, Run, Scene, explosion,
        frame::{flight, station_observation},
        landing_site, zebes,
    };
    use crate::state::video::{Oam, Registers, Video};
    use flow::modes::{SceneObservation, schedule_scene_cut};
    use scenes::explosion::state::ExplosionStage;

    let mut room = super::super::tests::state(Vec::new());
    let capacity = WholeEnergy::new(299).unwrap();
    room.health.energy.whole = WholeEnergy::new(61).unwrap();
    room.progress.inventory.supplies.energy_capacity = capacity;
    let mut station = explosion::State::start(
        zebes::SceneSeed {
            finished: 0,
            health: room.health,
            subtitles: scenes::zebes::content::SubtitleChoice::EnglishOnly,
            colours: zebes::Colours {
                palette: render::Palette(room.palette.current.0),
                effects: render::colour_effects::ColourEffectsState::all_free(
                    Rules::REFERENCE.station.effects.places,
                ),
            },
            oam: Oam::default(),
        },
        rooms::NamedStart::LandingSite,
    );
    station.scene.stage = ExplosionStage::Complete;
    let departure = DepartureState::dispatched(None);
    let carry = Carry {
        video: Video::default(),
        room: Room {
            placement: landing_site::Placement {
                room: data::id::RoomId(0),
                camera: [0; 2],
                samus: [0; 2],
            },
            station: 0,
        },
        landing: landing_site::State::new(
            landing_site::Area::Ceres,
            landing_site::AreaMaps::default(),
            landing_site::ShadowTilemaps {
                bg1: Vec::new(),
                bg2: Vec::new(),
            },
        ),
        progress: room.progress,
        publication: Registers::default(),
        random: 0,
    };
    let live = Run::from_station(station, departure, carry);
    let checkpoint = canonical::to_bytes(&live);
    let restored = canonical::from_bytes::<Run>(&checkpoint).unwrap();
    assert_eq!(restored, live);

    let mut flights = [live, restored].map(|run| {
        let Scene::Station(station) = &run.scene else {
            panic!("the checkpoint must contain the last station picture");
        };
        let observed = SceneObservation::Station(station_observation(station));
        let plan = schedule_scene_cut(&run.departure, observed);
        let start = plan
            .flight_entry()
            .expect("the completed station starts the flight");
        assert_eq!(start.health, room.health);
        let mut flying = flight(start.clone());
        flying.scene.stage = scenes::zebes::ZebesStage::Leaving;
        (run.carry, flying)
    });
    let checkpoint = canonical::to_bytes(&flights[1]);
    flights[1] = canonical::from_bytes(&checkpoint).unwrap();
    let content = zebes::tests::bare_content();
    for (mut carry, mut flying) in flights {
        let out = carry
            .flight_cut(
                &content,
                &mut flying,
                zebes::Frame {
                    rules: Rules::REFERENCE.flight,
                    cut: zebes::Cut::Finished,
                },
            )
            .unwrap();
        assert!(out.scene.requests.handoff.is_some());
        assert_eq!(
            flying.flow,
            zebes::Flow::Loading(rooms::NamedStart::LandingSite)
        );
        assert_eq!(flying.health, room.health.refilled(capacity));
    }
}
