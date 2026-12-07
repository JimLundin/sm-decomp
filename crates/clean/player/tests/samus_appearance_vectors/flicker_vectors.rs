use player::appearance::OrdinaryBodyDraw;
use player::health::ProtectionFrames;
use serde::Deserialize;
use types::{Parity, PushFrames};

use super::read_file;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlickerVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    protection_while_drawn: ProtectionFrames,
    push_time: PushFrames,
    timed_special_colour: bool,
    parity: Parity,
    body_drawn: bool,
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied protection flicker vectors executed"
)]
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
            vector.body_drawn,
            "{} ({}): body_drawn for {drawing:?}",
            vector.id,
            vector.source
        );
    }
    println!(
        "{} protection flicker vectors passed",
        file.protection_flicker.len()
    );
}
