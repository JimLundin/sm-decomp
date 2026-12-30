use super::AppearanceVectors;
use player::appearance::{
    Air, AppearanceMoves, DustArrival, DustClip, DustDrawing, LandingAtmosphereCleared,
    UnsupportedAir,
};
use serde::Deserialize;
use types::Side;

use super::body_vectors::{ArtContent, point};
use super::read_file;
use player::appearance::Figure;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Moves {
    pose_change: Option<Figure>,
    centre: [u16; 2],
    touchdown: player::appearance::TouchdownGraphics,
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
pub(crate) struct ArrivalVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    moves: Option<Moves>,
    half_heights: Vec<super::body_vectors::HalfHeight>,
    arrival: Arrival,
}

const VIEW: [u16; 2] = [0, 0];

impl ArrivalVector {
    fn run(&self) {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        let moves = match self.moves {
            Some(Moves {
                pose_change,
                centre,
                touchdown,
            }) => AppearanceMoves::Moved {
                pose_change,
                centre: point(centre),
                touchdown,
            },
            None => AppearanceMoves::Held,
        };
        let content = ArtContent::with_half_heights(self.half_heights.clone());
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
            moves.dust_drawing(point(VIEW), clip, |figure| content.half_height(figure)),
            Ok(expected),
            "{} ({}): the dust's arrival",
            self.id,
            self.source
        );
    }
}

#[test]
fn dust_arrival_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    for vector in &file.dust_arrival {
        vector.run();
    }
    assert_ne!(
        file.dust_arrival.len(),
        0,
        "file.dust_arrival must not be empty"
    );
}

#[derive(Deserialize)]
enum Report {
    None,
    Unsupported,
    Cleared(Figure),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AtmosphereVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    touchdown: player::appearance::TouchdownGraphics,
    air: AirName,
    figure: Figure,
    report: Report,
}

#[derive(Deserialize)]
enum AirName {
    Dry,
    Other,
}

#[test]
fn touchdown_atmosphere_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    for vector in &file.touchdown_atmosphere {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let moves = AppearanceMoves::Moved {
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
            Report::Unsupported => Err(UnsupportedAir { air: Air::Other }),
            &Report::Cleared(name) => Ok(Some(LandingAtmosphereCleared(name))),
        };
        assert_eq!(
            moves.landing_atmosphere(air, vector.figure),
            expected,
            "{} ({}): the touchdown's report",
            vector.id,
            vector.source
        );
    }
    assert_ne!(
        file.touchdown_atmosphere.len(),
        0,
        "file.touchdown_atmosphere must not be empty"
    );
}
