use actors::actor::Participation;
use core::convert::Infallible;
use data::assets::discovery as assets;
use data::spritemap::Spritemap;
use render::budget::{Placing, Rules};
use render::sprite::{
    self, SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrame,
    SpriteFrameOrder, SpriteLayer, SpritePicture, SpriteRank, SpriteSpan, SpriteWindow,
};
use scenes::discovery::scene::{DiscoveryScene, SoundOffer};
pub use scenes::discovery::state::{DiscoveryOrder, DiscoveryState};
pub use scenes::discovery::{Cut, CutEnd, DiscoveryReply, DiscoveryRequest, RoomView};
use scenes::discovery::{
    DiscoveryDrawing, DiscoveryRoom, Encounter, PictureGroup, Publication as Pictures,
};
use types::Pair;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Discovery {
    encounter: Encounter,
    maps: Vec<Spritemap>,
}

impl Discovery {
    pub fn new(scene: assets::Scene) -> Result<Self, &'static str> {
        scene.validate_pictures()?;
        Ok(Self {
            encounter: Encounter::new(scene.content),
            maps: scene.drawings,
        })
    }

    #[must_use]
    pub const fn scene(&self) -> &DiscoveryScene {
        &self.encounter.scene
    }

    pub fn turn<E>(
        &self,
        state: &mut DiscoveryState,
        cut: Cut,
        turn: impl FnMut() -> Result<RoomView, E>,
    ) -> Result<Publication, E> {
        let mut room = RoomTurn {
            turn,
            participation: Participation::Skipped,
        };
        let report = self.encounter.step(state, &mut room, cut)?;
        let groups = match report.picture {
            Pictures::Unpublished => None,
            Pictures::Empty => Some(Vec::new()),
            Pictures::Visible { groups, scroll } => Some(
                groups
                    .into_iter()
                    .map(|group| match group {
                        PictureGroup::Encounter(figures) => {
                            DrawGroup::Encounter(self.draw(figures, scroll))
                        }
                        PictureGroup::Room(()) => DrawGroup::Room,
                    })
                    .collect(),
            ),
        };
        Ok(Publication {
            room: room.participation,
            sounds: report.sounds,
            reply: report.reply,
            groups,
        })
    }

    fn draw(&self, figures: Vec<DiscoveryDrawing>, scroll: Pair<i32>) -> Vec<SceneFigure> {
        figures
            .into_iter()
            .filter_map(|drawing| {
                let art = self.maps.get(usize::from(drawing.sprite.drawing.0))?;
                let position = drawing.on_screen(scroll);
                Some(SceneFigure {
                    figure: art.wrapping_figure()?,
                    place: Pair {
                        x: scene_coordinate(position.x),
                        y: scene_coordinate(position.y),
                    },
                    row: SpriteColourRow::new(drawing.sprite.palette.0.to_le_bytes()[0] & 7)?,
                })
            })
            .collect()
    }

    pub(crate) fn scoped(&self, state: &mut DiscoveryState, frame: Frame) -> Publication {
        let result = self.turn(
            state,
            Cut {
                end: frame.cut,
                request: frame.request,
            },
            || Ok::<_, Infallible>(frame.room),
        );
        let Ok(output) = result;
        output
    }
}

pub(crate) const fn room_continues(state: &DiscoveryState) -> bool {
    Encounter::room_turn_pending(state)
}

struct RoomTurn<T> {
    turn: T,
    participation: Participation,
}

impl<E, T: FnMut() -> Result<RoomView, E>> DiscoveryRoom for RoomTurn<T> {
    type Error = E;
    type Figures = ();

    fn turn(&mut self) -> Result<RoomView, E> {
        self.participation = Participation::Ran;
        (self.turn)()
    }

    fn figures(&mut self) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub cut: CutEnd,
    pub request: Option<DiscoveryRequest>,
    pub room: RoomView,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SceneFigure {
    figure: SpriteFigure,
    place: Pair<i16>,
    row: SpriteColourRow,
}

const fn scene_coordinate(coordinate: i32) -> i16 {
    let [low, high, ..] = coordinate.to_le_bytes();
    i16::from_le_bytes([low, high])
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DrawGroup {
    Encounter(Vec<SceneFigure>),
    Room,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    pub room: Participation,
    pub sounds: Vec<SoundOffer>,
    pub reply: DiscoveryReply,
    groups: Option<Vec<DrawGroup>>,
}

const SCENE_ROWS: SpriteSpan = SpriteSpan {
    from: -128,
    to: 382,
};
const ROOM_LAYERS: [SpriteLayer; 2] = [SpriteLayer::Samus, SpriteLayer::SamusShots];

impl Publication {
    #[must_use]
    pub fn sprites(&self, room: &[SpriteDrawRequest<'_>]) -> Option<SpriteFrame> {
        let mut layers = Vec::new();
        let mut requests = Vec::new();
        for group in self.groups.as_ref()? {
            match group {
                DrawGroup::Encounter(figures) => {
                    layers.push(SpriteLayer::SceneObjects);
                    requests.extend(figures.iter().enumerate().filter_map(scene_request));
                }
                DrawGroup::Room => {
                    layers.extend(ROOM_LAYERS);
                    requests.extend_from_slice(room);
                }
            }
        }
        let order = SpriteFrameOrder::new(layers)?;
        Some(sprite::frame(Rules::REFERENCE, &order, &requests))
    }
}

fn scene_request((rank, figure): (usize, &SceneFigure)) -> Option<SpriteDrawRequest<'_>> {
    Some(SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank: SpriteRank::new(u8::try_from(rank).ok()?)?,
        figure: &figure.figure,
        place: figure.place,
        colours: SpriteColours::Replaced(figure.row),
        art_base: SpritePicture::FIRST,
        placing: Placing::Capped,
        clip: SpriteClip::Parks,
        window: Some(SpriteWindow {
            rows: SCENE_ROWS,
            columns: None,
        }),
    })
}
