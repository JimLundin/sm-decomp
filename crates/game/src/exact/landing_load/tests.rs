use super::*;

#[test]
fn a_prepared_cell_round_trips_through_its_word() {
    for word in [0x2c0f, 0x006f, 0x0000, 0x0338, 0x002f] {
        assert_eq!(word_cell(word).map(cell_word), Some(word));
    }
    assert_eq!(word_cell(0x4000), None);
}

#[test]
fn explored_cells_round_trip_through_squares() {
    let mut explored = MapCells::default();
    explored.0[0] = 1;
    explored.0[3] = 1 << 63 | 1 << 5;
    assert_eq!(cells(&squares(&explored)), Some(explored));
}

#[test]
fn queued_writes_set_every_component_or_none() {
    let writes = [ColourWrite(0x25), ColourWrite(0x4c), ColourWrite(0x91)];
    let grey = FixedColour {
        red: 2,
        green: 3,
        blue: 4,
    };
    let over_black = queued(FixedColour::default(), writes);
    assert_eq!(over_black, queued(grey, writes));
    assert_eq!(
        over_black,
        Ok(Some(colour(FixedColour {
            red: 5,
            green: 12,
            blue: 17
        })))
    );
    assert_eq!(queued(grey, [ColourWrite(0); 3]), Ok(None));
    let red_only = [ColourWrite(0x25), ColourWrite(0), ColourWrite(0)];
    assert_eq!(queued(grey, red_only), Err(PartialWrite));
}

#[test]
fn the_flight_display_round_trips() {
    let mut registers = Registers {
        forced_blank: true.into(),
        objects: ObjectSelect(3),
        mode: BgMode(7),
        mosaic: Mosaic(1),
        ..Registers::default()
    };
    registers.main_screen.insert(Layer::Objects);
    let settings = decode_display(&registers).unwrap();
    let mut encoded = registers;
    encode_display(&mut encoded, &settings).unwrap();
    assert_eq!(decode_display(&encoded), Some(settings));
}
