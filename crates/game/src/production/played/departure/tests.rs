use crate::production::played::tests;
use run_progress::{Pickup, Report, Rules};
use types::WholeEnergy;
use types::supplies::{Ammo, Stock, Supply};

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
    );
    assert_eq!(room.progress, expected);
    assert_eq!(room.health, health.refilled(capacity));
}

#[test]
fn checkpoint_restores_tank_progress_and_asks_for_the_next_fill() {
    use crate::production::{
        AdvanceInput, Production, ProductionContent, ProductionOutputs, ProductionRules,
        ProductionSeed,
    };
    let content = ProductionContent::Progress;
    let rules = ProductionRules::Progress(Rules::reference());
    let mut first = Production::admit(
        ProductionSeed::Progress(Box::default()),
        content.clone(),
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
    let first_output = first.advance(AdvanceInput::Progress(&pickup)).unwrap();
    let checkpoint = first.save().unwrap();
    let mut restored = Production::restore(&checkpoint, content, rules).unwrap();
    assert_eq!(restored.state(), first.state());
    assert_eq!(
        first_output,
        ProductionOutputs::Progress(run_progress::Asked::FillEnergy(
            WholeEnergy::new(199).unwrap()
        ))
    );
    assert_eq!(
        restored.advance(AdvanceInput::Progress(&pickup)).unwrap(),
        ProductionOutputs::Progress(run_progress::Asked::FillEnergy(
            WholeEnergy::new(299).unwrap()
        ))
    );
}

#[test]
fn completed_station_in_a_legacy_checkpoint_admits_the_flight() {
    use super::{
        Carry, CutEnd, CutTaken, DepartureCut, DepartureState, EntryDoor, Room, Rules, Run, Scene,
        explosion, landing_site, scene_mode, station_stage, take_cut, zebes,
    };
    use crate::state::video::{Oam, Registers, Video};
    use types::explosion::ExplosionStage;

    let mut room = super::super::tests::state(Vec::new());
    let capacity = WholeEnergy::new(173).unwrap();
    room.progress.inventory.supplies.energy_capacity = capacity;
    let mut station = explosion::State::start(
        0,
        room.health,
        explosion::Destination::LandingSite,
        false,
        zebes::Colours {
            palette: types::Palette(room.palette.screen),
            effects: types::colour_effects::ColourEffectsState::all_free(
                Rules::REFERENCE.station.effects.places,
            ),
        },
        Oam::default(),
    );
    station.scene.stage = ExplosionStage::Complete;
    let departure = DepartureState::dispatched(EntryDoor::NoDoor);
    let scene = Scene::Station(Box::new(station));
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
    let legacy = canonical::to_bytes(&(&scene, departure, &carry));
    let mut restored = canonical::from_bytes::<Run>(&legacy).unwrap();
    restored.restore_station_handoff();
    assert_eq!(canonical::to_bytes(&restored), legacy);

    let Scene::Station(station) = &restored.scene else {
        panic!("the checkpoint must contain the last station picture");
    };
    let report = scene_mode::station_work(
        station,
        restored.carry.progress.inventory.supplies.energy_capacity,
        restored.station_handed_on,
        || station_stage(station.scene.stage),
    )
    .unwrap();
    let next = take_cut(
        &mut restored.departure,
        DepartureCut::Scene(CutEnd::Unfinished, report),
    );
    let CutTaken::FlightStarts(start, _) = next else {
        panic!("the completed station must start the flight");
    };
    assert_eq!(start.run.capacity, capacity);
    assert_eq!(start.run.health, room.health);
    assert_ne!(start.run.health.energy.whole, start.run.capacity);
}
