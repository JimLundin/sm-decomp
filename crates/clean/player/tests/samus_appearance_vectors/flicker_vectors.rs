use player::appearance::{OrdinaryBodyDraw, TimedSpecialColour};
use player::health::ProtectionFrames;
use serde::Deserialize;
use types::{Parity, PushFrames};

use super::read_file;

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
enum ExpectedBody {
    Hidden,
    Drawn,
}

types::stored_choice!(ExpectedBody, false => Hidden, true => Drawn);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlickerVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    protection_while_drawn: ProtectionFrames,
    push_time: PushFrames,
    timed_special_colour: TimedSpecialColour,
    parity: Parity,
    body_drawn: ExpectedBody,
}

#[test]
fn protection_flicker_vectors() {
    let (file, _) = read_file();
    for vector in &file.protection_flicker {
        let drawing = OrdinaryBodyDraw {
            protection_while_drawn: vector.protection_while_drawn,
            push_time: vector.push_time,
            timed_special_colour: vector.timed_special_colour,
            finished_frame_parity: vector.parity,
        };
        assert_eq!(
            drawing.body_drawn(),
            matches!(vector.body_drawn, ExpectedBody::Drawn),
            "{} ({}): body_drawn for {drawing:?}",
            vector.id,
            vector.source
        );
    }
    super::report(format_args!(
        "{} protection flicker vectors passed",
        file.protection_flicker.len()
    ));
}
