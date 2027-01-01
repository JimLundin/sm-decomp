use crate::production::played::tests;
use session::progress::Supply;
use session::progress::{Pickup, Report, Rules};
use types::WholeEnergy;
use types::supplies::{Ammo, Stock};

fn with_capacity(
    progress: &session::progress::Progress,
    capacity: WholeEnergy,
) -> session::progress::Progress {
    let inventory = progress.inventory;
    let supplies = inventory.supplies;
    session::progress::Progress {
        inventory: session::progress::Inventory {
            supplies: types::supplies::Supplies {
                energy_capacity: capacity,
                ..supplies
            },
            ..inventory
        },
        ..progress.clone()
    }
}

#[test]
fn the_tank_request_updates_health_without_adding_energy_to_progress() {
    let seed = tests::state(Vec::new());
    let seed_health = seed.health;
    let mut room = super::super::State {
        health: player::health::State {
            energy: player::health::EnergyAmount {
                whole: WholeEnergy::new(61).unwrap(),
                fraction: 0x8000,
            },
            ..seed_health
        },
        ..seed
    };
    let mut progress = three_missiles();
    let health = room.health;
    let capacity = WholeEnergy::new(199).unwrap();
    let expected = with_capacity(&progress, capacity);
    let rules = Rules::reference();
    room.record_progress(
        &mut progress,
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
    assert_eq!(progress, expected);
    assert_eq!(room.health, health.refilled(capacity));
}

#[test]
fn checkpoint_restores_tank_progress_and_asks_for_the_next_fill() {
    use crate::production::{Bus, Content, Production, System};
    let rules = crate::production::Rules {
        progress: Rules::reference(),
        ..crate::production::Rules::default()
    };
    let mut first = Production::admit_world(
        crate::State {
            progress: Some(session::progress::Progress::default()),
            ..crate::State::default()
        },
        types::set_of([System::Progress]),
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
    let mut restored = Production::restore(&checkpoint, Content::default(), rules).unwrap();
    assert_eq!(restored.progress(), first.progress());
    let fill = |energy| Bus {
        progress: Some(session::progress::Asked::FillEnergy(
            WholeEnergy::new(energy).unwrap(),
        )),
        ..Bus::default()
    };
    assert_eq!(first_output, fill(199));
    assert_eq!(
        restored.advance(pickup.as_slice().into()).unwrap(),
        fill(299)
    );
}

#[derive(serde::Serialize, serde::Deserialize)]
struct DepartingFlight {
    carry: super::Carry,
    flying: super::zebes::State,
}

fn completed_station(
    health: player::health::State,
    palette: &render::Palette,
    rules: super::Rules,
) -> super::explosion::State {
    let scenes::explosion::StationState {
        scene,
        carried,
        places,
    } = scenes::explosion::HandOn {
        health,
        subtitles: scenes::zebes::content::SubtitleChoice::EnglishOnly,
        palette: Box::new(palette.clone()),
        sprites: crate::exact::sprites::table::admit(
            render::budget::Rules::REFERENCE,
            &crate::state::video::Oam::default(),
        )
        .unwrap(),
        destination: types::NamedStart::LandingSite,
    }
    .admit(rules.effects.places)
    .unwrap();
    super::explosion::State {
        model: scenes::explosion::StationState {
            scene: scenes::explosion::state::ExplosionState {
                stage: scenes::explosion::state::ExplosionStage::Complete,
                ..scene
            },
            carried,
            places,
        },
    }
}

fn ceres_carry() -> super::Carry {
    super::Carry {
        room: super::Room {
            placement: super::landing_site::Placement {
                room: rooms::loader::RoomId(0),
                camera: [0; 2],
                samus: [0; 2],
            },
            station: 0,
        },
        landing: super::landing_site::State::new(
            super::landing_site::Area::Ceres,
            super::landing_site::AreaMaps::default(),
            super::landing_site::ShadowTilemaps {
                bg1: Vec::new(),
                bg2: Vec::new(),
            },
        ),
    }
}

fn depart(run: super::Run, health: player::health::State) -> DepartingFlight {
    use flow::modes::{SceneObservation, schedule_scene_cut};
    let current = run
        .scene
        .station()
        .expect("the checkpoint must contain the last station picture");
    let observed = SceneObservation::Station(
        current
            .model
            .observe(scenes::blackout::FinishedPasses(0), None)
            .unwrap(),
    );
    let plan = schedule_scene_cut(&run.departure, observed);
    let start = plan
        .flight_entry()
        .expect("the completed station starts the flight");
    assert_eq!(start.health, health);
    let mut flying = super::frame::flight(start.clone());
    flying.leave();
    DepartingFlight {
        carry: run.carry,
        flying,
    }
}

fn fly_finished_frame(
    flying: &mut super::zebes::State,
    video: &mut crate::state::video::Video,
    capacity: WholeEnergy,
    rules: super::Rules,
) -> super::zebes::Output {
    let mut clock = crate::production::played::tests::clock();
    let frame = super::zebes::Frame {
        rules: rules.flight(),
        cut: super::zebes::Cut::Finished,
        capacity,
    };
    flying
        .advance(
            crate::production::played::frame::Screen {
                video,
                clock: &mut clock,
            },
            &super::zebes::tests::bare_content(),
            frame,
        )
        .unwrap()
}

#[test]
fn station_checkpoint_uses_the_scene_model_encoding() {
    let room = super::super::tests::state(Vec::new());
    let health = player::health::State::start_of_play(WholeEnergy::new(61).unwrap());
    let station = completed_station(health, &room.palette.current, super::Rules::REFERENCE);
    let model = canonical::try_to_bytes(&station.model).unwrap();
    assert_eq!(canonical::try_to_bytes(&station).unwrap(), model);
    assert_eq!(
        canonical::from_bytes::<super::explosion::State>(&model).unwrap(),
        station
    );
}

#[test]
fn completed_station_and_restored_flight_refill_from_carried_progress() {
    use super::{DepartureState, Run, zebes};
    use crate::state::video::Video;

    let room = super::super::tests::state(Vec::new());
    let capacity = WholeEnergy::new(299).unwrap();
    let health = player::health::State::start_of_play(WholeEnergy::new(61).unwrap());
    let rules = super::Rules {
        effects: effects::palette::Rules {
            places: core::num::NonZeroU8::new(3).unwrap(),
        },
        ..super::Rules::REFERENCE
    };
    let station = completed_station(health, &room.palette.current, rules);
    let mut video = Video::default();
    let live = Run::from_station(station, DepartureState::dispatched(None), ceres_carry());
    let checkpoint = canonical::try_to_bytes(&live).unwrap();
    let restored = canonical::from_bytes::<Run>(&checkpoint).unwrap();
    assert_eq!(restored, live);

    let flights = [live, restored].map(|run| depart(run, health));
    let [_, to_encode] = &flights;
    let saved_flight = canonical::try_to_bytes(to_encode).unwrap();
    let reopened_flight = canonical::from_bytes(&saved_flight).unwrap();
    let [live_flight, from_station_checkpoint] = flights;
    drop(from_station_checkpoint);
    for DepartingFlight { mut flying, .. } in [live_flight, reopened_flight] {
        let out = fly_finished_frame(&mut flying, &mut video, capacity, rules);
        assert_ne!(
            out.scene.requests.handoff, None,
            "the finished flight must ask for the handoff"
        );
        assert_eq!(
            flying.flow,
            zebes::Flow::Loading(types::NamedStart::LandingSite)
        );
        assert_eq!(flying.health, health.refilled(capacity));
    }
}

impl super::Scene {
    fn station(&self) -> Option<&super::explosion::State> {
        match self {
            Self::Station(station) => Some(station.as_ref()),
            Self::Flight(_) => None,
        }
    }
}

fn three_missiles() -> session::progress::Progress {
    let defaults = session::progress::Progress::default();
    session::progress::Progress {
        inventory: session::progress::Inventory {
            supplies: defaults.inventory.supplies.with_stock(
                Ammo::Missiles,
                Stock {
                    count: 3,
                    capacity: 5,
                },
            ),
            ..defaults.inventory
        },
        ..defaults
    }
}
