use super::Remembered;
use core::num::Wrapping;
use run_progress::Supply;
use types::WholeEnergy;

#[test]
fn handoff_keeps_live_energy_and_the_rest_of_progress() {
    let mut room = super::super::tests::state(Vec::new());
    room.health.energy.whole = WholeEnergy::new(61).unwrap();
    room.health.energy.fraction = 0x8000;
    room.progress.inventory.held.0[Supply::Missiles] = Wrapping(3);
    room.progress.opened.0.insert(types::DoorId(1));

    let mut expected = room.progress.clone();
    expected.inventory.held.0[Supply::Energy] = Wrapping(61);
    assert_eq!(room.departure_progress(), Remembered::from(&expected));
}

#[test]
fn completed_station_in_a_legacy_checkpoint_admits_the_flight() {
    use super::{
        Carry, CutEnd, CutTaken, DepartureCut, DepartureState, EntryDoor, Room, Rules, Run, Scene,
        explosion, landing_site, scene_mode, station_stage, take_cut, zebes,
    };
    use crate::state::video::{Oam, Registers, Video};
    use types::explosion::ExplosionStage;

    let room = super::super::tests::state(Vec::new());
    let mut station = explosion::State::start(
        0,
        room.health,
        99,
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
        progress: room.departure_progress(),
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
    let report = scene_mode::station_work(station, restored.station_handed_on, || {
        station_stage(station.scene.stage)
    })
    .unwrap();
    let next = take_cut(
        &mut restored.departure,
        DepartureCut::Scene(CutEnd::Unfinished, report),
    );
    assert!(matches!(next, CutTaken::FlightStarts(_, _)));
}
