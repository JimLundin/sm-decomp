use super::AppearanceVectors;
use super::CheckpointRestore;
use core::num;

use enum_map::EnumMap;
use player::appearance::{
    Appearance, AppearanceRules, Dust, DustArrival, DustClip, DustDrawing, DustLook, DustPlacement,
    FramePart, RoomPoint,
};
use serde::Deserialize;
use types::{Pair, Side, set_of};

use super::{frame, kept, moving_content, play, read_file, untouched};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DustVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(crate) _entries: Vec<String>,
    before: Puff,
    inputs: DrawInputs,
    after: Puff,
    placement: Picture,
    #[serde(default)]
    clip: ClipFixture,
    #[serde(default)]
    restore: CheckpointRestore,
}

#[derive(Deserialize, Default)]
enum ClipFixture {
    #[default]
    Reference,
    Adjusted,
}

impl ClipFixture {
    fn content(&self) -> DustClip {
        match self {
            Self::Reference => DustClip::reference(),
            Self::Adjusted => DustClip(EnumMap::from_array([1, 4, 2, 3].map(visit_length))),
        }
    }
}

fn visit_length(visits: u16) -> num::NonZeroU16 {
    num::NonZeroU16::new(visits).expect("expected positive visit length")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Puff {
    centre: Option<[u16; 2]>,
    look: Option<DustLook>,
    visits_left: Option<num::NonZeroU16>,
}

impl Puff {
    fn state(&self) -> Option<Dust> {
        match (self.centre, self.look, self.visits_left) {
            (None, None, None) => Some(None),
            (Some(centre), Some(look), Some(visits_left)) => Some(Some(Dust {
                centre: point(centre),
                look,
                visits_left,
            })),
            _ => None,
        }
        .expect("expected all three dust quantities or none")
    }
}

#[derive(Deserialize, Default)]
enum Arrival {
    #[default]
    None,
    DryTouchdown,
    WallJump,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DustDraw {
    Fresh,
    Skipped,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawInputs {
    view: [u16; 2],
    fresh: Option<DustDraw>,
    #[serde(default)]
    arrival: Arrival,
    facing: Option<Side>,
    centre: Option<[u16; 2]>,
    half_height: Option<u16>,
}

impl DrawInputs {
    fn drawing(&self, clip: DustClip) -> DustDrawing {
        let arrival = match (&self.arrival, self.facing, self.centre, self.half_height) {
            (Arrival::None, None, None, None) => Some(DustArrival::None),
            (Arrival::DryTouchdown, None, None, None) => Some(DustArrival::DryTouchdown),
            (Arrival::WallJump, Some(facing), Some(centre), Some(half_height)) => {
                Some(DustArrival::WallJump {
                    facing,
                    centre: point(centre),
                    half_height,
                })
            }
            _ => None,
        }
        .expect("expected complete pose geometry only for a wall-jump arrival");
        if self.fresh.unwrap_or(DustDraw::Fresh) == DustDraw::Fresh {
            DustDrawing::Fresh {
                arrival,
                view: point(self.view),
                clip,
            }
        } else {
            DustDrawing::Skipped
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Picture {
    left: Option<u8>,
    top: Option<u8>,
    look: Option<DustLook>,
}

impl Picture {
    fn placement(&self) -> DustPlacement {
        match (self.left, self.top, self.look) {
            (None, None, None) => Some(DustPlacement::None),
            (Some(left), None, None) => Some(DustPlacement::HorizontalOnly { left }),
            (Some(left), Some(top), Some(look)) => {
                Some(DustPlacement::SmallSprite { left, top, look })
            }
            _ => None,
        }
        .expect("expected no placement, only a horizontal coordinate, or a complete sprite")
    }
}

fn point([x, y]: [u16; 2]) -> RoomPoint {
    Pair {
        x: num::Wrapping(x),
        y: num::Wrapping(y),
    }
}

impl DustVector {
    fn run(&self) {
        let before = Appearance {
            dust: self.before.state(),
            ..untouched()
        };
        let mut state = if self.restore == CheckpointRestore::Restore {
            kept(before)
        } else {
            before
        };
        let placement = state.draw_kick_dust(self.inputs.drawing(self.clip.content()));
        assert_eq!(
            state,
            Appearance {
                dust: self.after.state(),
                ..before
            },
            "{} ({}): appearance State after drawing",
            self.id,
            self.source
        );
        assert_eq!(
            placement,
            self.placement.placement(),
            "{} ({}): dust placement",
            self.id,
            self.source
        );
    }
}

#[test]
fn wall_jump_dust_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    for vector in &file.wall_jump_dust {
        vector.run();
    }
    assert_ne!(
        file.wall_jump_dust.len(),
        0,
        "file.wall_jump_dust must not be empty"
    );
}

#[test]
fn a_frame_keeps_the_puff_until_drawing_or_initialization() {
    let AppearanceVectors { file, library } = read_file();
    let case = file.appearance_work.first();
    let before = Appearance {
        dust: Some(Dust {
            centre: point([210, 615]),
            look: DustLook::First,
            visits_left: num::NonZeroU16::MIN,
        }),
        ..untouched()
    };
    let content = moving_content(&case.id, &case.inputs, &library);
    let drawing = frame(&case.inputs, set_of([FramePart::Drawing]));
    let carried = play(before, &drawing, &content, &AppearanceRules::VANILLA).after;
    assert_eq!(
        carried.dust, before.dust,
        "dust waits for its own drawing opportunity"
    );
    let initialization = frame(&case.inputs, set_of([FramePart::Initialization]));
    let initialized = play(
        carried,
        &initialization,
        &content,
        &AppearanceRules::VANILLA,
    )
    .after;
    assert_eq!(initialized.dust, None, "dust starts absent");
}
