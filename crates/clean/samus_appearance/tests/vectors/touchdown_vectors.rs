//! Runs what her moves bring the dust and the landing atmosphere.

use samus_appearance::{
    Air, DustArrival, DustClip, DustDrawing, HerMoves, LandingAtmosphereCleared, UnsupportedAir,
};
use serde::Deserialize;
use types::Side;

use super::body_vectors::{ArtContent, point};
use super::{figure, read_file};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Moves {
    pose_change: Option<String>,
    centre: [u16; 2],
    touchdown: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WallJump {
    facing: Side,
    centre: [u16; 2],
    half_height: u16,
}

#[derive(Deserialize)]
enum Arrival {
    None,
    DryTouchdown,
    Skipped,
    WallJump(WallJump),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrivalVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    moves: Option<Moves>,
    half_heights: Vec<(String, u16)>,
    arrival: Arrival,
}

/// The invented scrolled view of every arrival vector.
const VIEW: [u16; 2] = [0, 0];

impl ArrivalVector {
    fn run(&self) {
        let moves = self
            .moves
            .as_ref()
            .map_or(HerMoves::Held, |moves| HerMoves::Moved {
                pose_change: moves.pose_change.as_deref().map(figure),
                centre: point(moves.centre),
                touchdown: moves.touchdown,
            });
        let content = ArtContent {
            half_heights: self
                .half_heights
                .iter()
                .map(|(name, half_height)| (figure(name), *half_height))
                .collect(),
            ..ArtContent::default()
        };
        let clip = DustClip::reference();
        let fresh = |arrival| DustDrawing::Fresh {
            arrival,
            view: point(VIEW),
            clip,
        };
        let expected = match &self.arrival {
            Arrival::None => fresh(DustArrival::None),
            Arrival::DryTouchdown => fresh(DustArrival::DryTouchdown),
            Arrival::Skipped => DustDrawing::Skipped,
            Arrival::WallJump(wall_jump) => fresh(DustArrival::WallJump {
                facing: wall_jump.facing,
                centre: point(wall_jump.centre),
                half_height: wall_jump.half_height,
            }),
        };
        assert_eq!(
            moves.dust_drawing(point(VIEW), clip, &content),
            Ok(expected),
            "{} ({}): the dust's arrival",
            self.id,
            self.source
        );
    }
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied dust arrival vectors executed"
)]
fn dust_arrival_vectors() {
    let (file, _) = read_file();
    for vector in &file.dust_arrival {
        vector.run();
    }
    println!("{} dust arrival vectors passed", file.dust_arrival.len());
}

#[derive(Deserialize)]
enum Report {
    None,
    Unsupported,
    Cleared(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AtmosphereVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    touchdown: bool,
    air: AirName,
    figure: String,
    report: Report,
}

#[derive(Deserialize)]
enum AirName {
    Dry,
    Other,
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied touchdown atmosphere vectors executed"
)]
fn touchdown_atmosphere_vectors() {
    let (file, _) = read_file();
    for vector in &file.touchdown_atmosphere {
        let moves = HerMoves::Moved {
            pose_change: None,
            centre: point(VIEW),
            touchdown: vector.touchdown,
        };
        let air = match vector.air {
            AirName::Dry => Air::Dry,
            AirName::Other => Air::Other,
        };
        let expected = match &vector.report {
            Report::None => Ok(None),
            Report::Unsupported => Err(UnsupportedAir),
            Report::Cleared(name) => Ok(Some(LandingAtmosphereCleared(figure(name)))),
        };
        assert_eq!(
            moves.landing_atmosphere(air, figure(&vector.figure)),
            expected,
            "{} ({}): the touchdown's report",
            vector.id,
            vector.source
        );
    }
    println!(
        "{} touchdown atmosphere vectors passed",
        file.touchdown_atmosphere.len()
    );
}
