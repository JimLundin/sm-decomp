use super::{ColourWrite, ColourWriteFault, FixedColour, colour, queued};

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
    assert_eq!(queued(grey, red_only), Err(ColourWriteFault::Partial));
}
