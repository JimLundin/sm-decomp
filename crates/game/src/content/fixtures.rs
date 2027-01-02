use data::assets::actors::{Actors, BeaconColours, CeresDoorColours, CeresRidleyColours, Getaway};
use data::assets::art::{Colour, PaletteSet, RowColours, TileSheet};
use data::assets::tilesets::{BlockSource, Tileset};

pub(crate) fn actors() -> Actors {
    let black = std::array::repeat(Colour::BLACK);
    let wall = types::Pair {
        x: types::Px::default(),
        y: types::Px::default(),
    };
    Actors {
        species: types::keyed::Table::default(),
        common: RowColours::BLACK,
        flash: RowColours::BLACK,
        ceres_doors: CeresDoorColours {
            calm: black,
            escape: black,
        },
        beacon: BeaconColours {
            sets: std::array::repeat(std::array::repeat(Colour::BLACK)),
        },
        ceres_ridley: CeresRidleyColours {
            door: RowColours::BLACK,
            baby: RowColours::BLACK,
            rest: black,
            glow1: black,
            glow2: black,
            glow3: black,
            eye_steps: Vec::new(),
            body_sets: Vec::new(),
            getaway: Getaway {
                left_wall: wall,
                right_wall: wall,
                body_colours: std::array::repeat(Colour::BLACK),
                wall_colours: std::array::repeat(Colour::BLACK),
            },
        },
        ceres_tail_worth: 0,
        ceres_door_radius: actors::door::REFERENCE_DOOR_RADIUS,
    }
}

pub(crate) fn tileset() -> Tileset {
    Tileset {
        sheet: TileSheet::default(),
        looks: Vec::new(),
        palettes: PaletteSet::default(),
        block_source: BlockSource::Own,
    }
}

pub(crate) fn starts() -> data::assets::start::Starts {
    use data::assets::start::{Names, PlaceRow, StartKey, StartPlace, Starts};
    let key = StartKey {
        area: data::room::Area::Ceres,
        number: 0,
    };
    let origin = types::Pair { x: 0, y: 0 };
    let place = StartPlace {
        room: None,
        doorway: None,
        view: origin,
        samus: origin,
    };
    let places = types::keyed::Table::new(Vec::from([PlaceRow { key, value: place }])).unwrap();
    Starts::new(
        places,
        Names {
            station: key,
            landing: key,
            elsewhere: None,
        },
    )
    .unwrap()
}
