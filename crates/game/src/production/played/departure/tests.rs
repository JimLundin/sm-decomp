use crate::production::played::tests;
use session::progress::Supply;
use session::progress::{Pickup, Report, Rules};
use types::WholeEnergy;
use types::supplies::{Ammo, Stock};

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
    let mut progress = session::progress::Progress::default();
    progress.inventory.supplies.ammunition[Ammo::Missiles] = Stock {
        count: 3,
        capacity: 5,
    };
    let health = room.health;
    let mut expected = progress.clone();
    let capacity = WholeEnergy::new(199).unwrap();
    expected.inventory.supplies.energy_capacity = capacity;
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
    assert_eq!(restored.world(), first.world());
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
) -> super::explosion::State {
    let scenes::explosion::StationState {
        scene,
        carried,
        places,
    } = scenes::explosion::HandOn {
        health,
        subtitles: scenes::zebes::content::SubtitleChoice::EnglishOnly,
        palette: Box::new(palette.clone()),
        sprites: crate::state::video::Oam::default(),
        destination: types::NamedStart::LandingSite,
    }
    .admit(super::Rules::REFERENCE.station.effects.places)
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

#[test]
fn completed_station_and_restored_flight_refill_from_carried_progress() {
    use super::{Carry, DepartureState, Room, Rules, Run, frame::flight, landing_site, zebes};
    use crate::state::video::Video;
    use flow::modes::{SceneObservation, schedule_scene_cut};

    let room = super::super::tests::state(Vec::new());
    let capacity = WholeEnergy::new(299).unwrap();
    let health = player::health::State::start_of_play(WholeEnergy::new(61).unwrap());
    let station = completed_station(health, &room.palette.current);
    let departure = DepartureState::dispatched(None);
    let mut video = Video::default();
    let carry = Carry {
        room: Room {
            placement: landing_site::Placement {
                room: rooms::loader::RoomId(0),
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
    };
    let live = Run::from_station(station, departure, carry);
    let checkpoint = canonical::try_to_bytes(&live).unwrap();
    let restored = canonical::from_bytes::<Run>(&checkpoint).unwrap();
    assert_eq!(restored, live);

    let flights = [live, restored].map(|run| {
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
        let mut flying = flight(start.clone());
        flying.scene.stage = scenes::zebes::ZebesStage::Leaving;
        DepartingFlight {
            carry: run.carry,
            flying,
        }
    });
    let [_, to_encode] = &flights;
    let saved_flight = canonical::try_to_bytes(to_encode).unwrap();
    let reopened_flight = canonical::from_bytes(&saved_flight).unwrap();
    let [live_flight, from_station_checkpoint] = flights;
    drop(from_station_checkpoint);
    let content = zebes::tests::bare_content();
    for DepartingFlight { mut flying, .. } in [live_flight, reopened_flight] {
        let mut clock = crate::production::played::tests::clock();
        let out = flying
            .advance(
                (&mut video, &content),
                (
                    zebes::Frame {
                        rules: Rules::REFERENCE.flight,
                        cut: zebes::Cut::Finished,
                    },
                    &mut clock,
                ),
                capacity,
            )
            .unwrap();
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
