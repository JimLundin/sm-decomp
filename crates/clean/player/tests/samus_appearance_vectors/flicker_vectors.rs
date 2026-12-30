use super::AppearanceVectors;
use player::appearance::{OrdinaryBodyDraw, TimedSpecialColour};
use player::health::ProtectionFrames;
use serde::Deserialize;
use types::{Parity, PushFrames};

use super::read_file;

#[derive(Clone, Copy, Deserialize)]
enum ExpectedBody {
    Hidden,
    Drawn,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FlickerVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    protection_while_drawn: ProtectionFrames,
    push_time: PushFrames,
    timed_special_colour: TimedSpecialColour,
    parity: Parity,
    body_drawn: ExpectedBody,
}

#[test]
fn protection_flicker_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    for vector in &file.protection_flicker {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let drawing = OrdinaryBodyDraw {
            protection_while_drawn: vector.protection_while_drawn,
            push_time: vector.push_time,
            timed_special_colour: vector.timed_special_colour,
            finished_frame_parity: vector.parity,
        };
        assert_eq!(
            drawing.is_body_drawn(),
            matches!(vector.body_drawn, ExpectedBody::Drawn),
            "{} ({}): body_drawn for {drawing:?}",
            vector.id,
            vector.source
        );
    }
    assert_ne!(
        file.protection_flicker.len(),
        0,
        "file.protection_flicker must not be empty"
    );
}
