use core::num;

use enum_map::{Enum, EnumMap};
use render::light::{FadeCount, ScreenLight};
use serde::{Deserialize, Serialize};

use crate::refusal::SceneDataFault;
use types::program::Frames;

use render::colour_effects::ColourEffectRef;
use render::plane::PlanePose;
use render::sprite::{SpriteColourRow, SpriteFigure};
use types::bounded::Bounded;
use types::program;
use types::program::clip::{self, Clip};
use types::{Fixed, Pair, bounded_quantity};

const OPENING_DARK_FRAMES: u16 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplosionStage {
    Pending(DarkFrames),
    WaitingForMusic,
    Revealing,
    Station,
    Departing,
    Holding(Frames),
    Dimming,
    Complete,
}

bounded_quantity! {
    pub struct DarkFrames(Bounded<u8, 0, OPENING_DARK_FRAMES>) as u8;
}

impl DarkFrames {
    pub const OPENING: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn one_fewer(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaneView {
    Uninstalled,
    Station,
    Gunship,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PictureAge(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum AsteroidField {
    Large,
    Small,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BackdropFrame {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum BurstGroup {
    Final,
    First,
    Middle,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BurstId {
    pub group: BurstGroup,
    pub occurrence: num::NonZeroU8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Burst {
    pub id: BurstId,
    pub cursor: program::Cursor,
    pub position: Pair<Fixed>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplosionState {
    pub stage: ExplosionStage,
    pub light: ScreenLight,
    pub fade: FadeCount,
    pub pose: PlanePose,
    pub view: PlaneView,
    pub age: PictureAge,
    pub asteroids: EnumMap<AsteroidField, Fixed>,
    pub bursts: Vec<Burst>,
}

impl ExplosionState {
    #[must_use]
    pub fn begun() -> Self {
        Self {
            stage: ExplosionStage::Pending(DarkFrames::OPENING),
            light: ScreenLight::BLACK,
            fade: FadeCount::ZERO,
            pose: PlanePose::CLEARED,
            view: PlaneView::Uninstalled,
            age: PictureAge(0),
            asteroids: EnumMap::default(),
            bursts: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtSet(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpacePalette(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationFlashStyle(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapDrawing(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingReference(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteDrawing {
    pub reference: DrawingReference,
    pub figure: SpriteFigure,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureColours {
    pub name: String,
    pub row: SpriteColourRow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsteroidContent {
    pub start: Pair<i16>,
    pub speed: Fixed,
    pub drawing: SpriteDrawing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackdropContent {
    pub place: Pair<i16>,
    pub drawings: EnumMap<BackdropFrame, SpriteDrawing>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkyContent {
    pub asteroids: EnumMap<AsteroidField, AsteroidContent>,
    pub backdrop: BackdropContent,
    pub palette: PictureColours,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BurstShow {
    Blank,
    Drawing(SpriteDrawing),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "BurstTrackContent")]
pub struct BurstTrack {
    program: program::Program<Clip<BurstShow>>,
    pub palette: PictureColours,
}

impl BurstTrack {
    pub fn new(
        program: program::Program<Clip<BurstShow>>,
        palette: PictureColours,
    ) -> Result<Self, SceneDataFault> {
        let BurstPass { shows, .. } =
            burst_pass(program.steps()).ok_or(SceneDataFault::BurstTrackShape)?;
        match shows {
            PassShows::Refused => Err(SceneDataFault::BurstTrackShows),
            PassShows::Shows => Ok(Self { program, palette }),
        }
    }

    #[must_use]
    pub const fn program(&self) -> &program::Program<Clip<BurstShow>> {
        &self.program
    }

    fn has_repeat_after(&self, counter: program::Times) -> bool {
        matches!(
            burst_pass(self.program.steps()),
            Some(BurstPass { repeat: Some(passes), .. }) if counter < passes
        )
    }

    pub(super) fn is_cursor_valid(&self, cursor: program::Cursor) -> bool {
        if cursor.at == clip::START.at {
            cursor.counter.is_none()
        } else {
            let admitted = clip::can_admit(
                program::Cursor {
                    counter: None,
                    ..cursor
                },
                self.program(),
            );
            match cursor.counter {
                Some(counter) => admitted && self.has_repeat_after(counter),
                None => admitted,
            }
        }
    }
}

#[derive(Clone, Copy)]
enum PassShows {
    Shows,
    Refused,
}

fn pass_shows(shows: &[program::Step<Clip<BurstShow>>]) -> PassShows {
    if shows.is_empty()
        || shows
            .iter()
            .any(|step| !matches!(step, program::Step::Show { .. }))
    {
        PassShows::Refused
    } else {
        PassShows::Shows
    }
}

struct BurstPass {
    shows: PassShows,
    repeat: Option<program::Times>,
}

fn burst_pass(rows: &[program::Step<Clip<BurstShow>>]) -> Option<BurstPass> {
    let [pass @ .., program::Step::End] = rows else {
        return None;
    };
    match pass {
        [shows @ .., program::Step::Repeat { from, times }]
            if clip::START.at == program::At::Before(*from) =>
        {
            Some(BurstPass {
                shows: pass_shows(shows),
                repeat: Some(*times),
            })
        }
        [.., program::Step::Repeat { .. }] => None,
        shows => Some(BurstPass {
            shows: pass_shows(shows),
            repeat: None,
        }),
    }
}

#[derive(Deserialize)]
#[serde(rename = "BurstTrack")]
struct BurstTrackContent {
    program: program::Program<Clip<BurstShow>>,
    palette: PictureColours,
}

impl TryFrom<BurstTrackContent> for BurstTrack {
    type Error = SceneDataFault;

    fn try_from(content: BurstTrackContent) -> Result<Self, Self::Error> {
        Self::new(content.program, content.palette)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplosionScene {
    pub art: ArtSet,
    pub space_palette: SpacePalette,
    pub navigation_light: ColourEffectRef,
    pub flash_style: StationFlashStyle,
    pub ship_front: MapDrawing,
    pub empty_drawing: MapDrawing,
    pub pivot: Pair<i16>,
    pub sky: SkyContent,
    pub tracks: EnumMap<BurstGroup, BurstTrack>,
}
