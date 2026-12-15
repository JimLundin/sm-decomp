use crate::intent::SpriteDraw;
use actors::actor::Participation;
use core::convert::Infallible;
use data::assets::discovery as assets;
use data::spritemap::Spritemap;
use scenes::discovery::scene::{
    Animation, DiscoveryScene, DrawingRef, DropletContent, FragmentContent, PaletteRef,
    ShellPictures, Shown, SoundOffer, SoundRef, SpriteRef, Track,
};
pub use scenes::discovery::state::{DiscoveryOrder, DiscoveryState};
pub use scenes::discovery::{CutEnd, DiscoveryReply, DiscoveryRequest, RoomView};
use scenes::discovery::{
    DiscoveryDrawing, DiscoveryRoom, Encounter, PictureGroup, Publication as Pictures,
};
use types::{Pair, QueueAllowance};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discovery {
    encounter: Encounter,
    maps: Vec<Spritemap>,
}

impl Discovery {
    pub fn new(scene: assets::Scene) -> Result<Self, &'static str> {
        let sprite = |picture| {
            scene
                .drawings
                .get(usize::from(picture))
                .ok_or("discovery picture")?;
            Ok(SpriteRef {
                drawing: DrawingRef(picture),
                palette: PaletteRef(u16::from(scene.palette)),
            })
        };
        let shown = |frame: assets::Frame| -> Result<_, &'static str> {
            Ok(Shown {
                sprite: sprite(frame.picture)?,
                hold: frame.hold,
            })
        };
        let animation = |clip: assets::Clip| -> Result<_, &'static str> {
            Ok(Animation::new(
                shown(clip.first)?,
                clip.rest.into_iter().map(shown).collect::<Result<_, _>>()?,
            ))
        };
        let flight = |flight: assets::Flight| -> Result<_, &'static str> {
            Ok((
                sprite(flight.picture)?,
                flight.drift,
                Track::new(flight.path).ok_or("discovery motion")?,
            ))
        };
        let fragments = scene
            .fragments
            .into_iter()
            .map(|(anchor, f)| {
                let (sprite, drift, track) = flight(f)?;
                Ok(FragmentContent {
                    sprite,
                    anchor,
                    drift,
                    track,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        let droplets = scene
            .drops
            .into_iter()
            .map(|f| {
                let (sprite, drift, track) = flight(f)?;
                Ok(DropletContent {
                    sprite,
                    drift,
                    track,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        let offer = |library, code| SoundOffer {
            sound: SoundRef(u16::from_be_bytes([library, code])),
            allowance: QueueAllowance(6),
        };
        let content = DiscoveryScene {
            home: scene.home,
            shell: ShellPictures {
                closed: sprite(scene.closed)?,
                hatch: animation(scene.hatch)?,
                spent: sprite(scene.spent)?,
                scatter_at: scene.release_at,
                release_at: scene.release_at,
            },
            baby: animation(scene.pulse)?,
            fragments,
            droplets,
            splash: animation(scene.splash)?,
            hatch_sound: offer(2, scene.hatch_sound),
            cry_sound: offer(3, scene.cry),
        };
        Ok(Self {
            encounter: Encounter::new(content),
            maps: scene.drawings,
        })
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
        let report = self
            .encounter
            .step(state, &mut room, cut.request, cut.end)?;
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

    fn draw(&self, figures: Vec<DiscoveryDrawing>, scroll: Pair<i32>) -> SpriteDraw {
        let mut draw = SpriteDraw::default();
        for figure in figures {
            self.draw_figure(&mut draw, figure, scroll);
        }
        draw
    }

    fn draw_figure(&self, draw: &mut SpriteDraw, figure: DiscoveryDrawing, scroll: Pair<i32>) {
        let Some(map) = self.maps.get(usize::from(figure.sprite.drawing.0)) else {
            return;
        };
        let start = draw.pieces.len();
        draw.place(map, figure.on_screen(scroll));
        for piece in draw.pieces.iter_mut().skip(start) {
            piece.look.palette = figure.sprite.palette.0.to_le_bytes()[0];
        }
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
pub struct Cut {
    pub end: CutEnd,
    pub request: Option<DiscoveryRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub cut: CutEnd,
    pub request: Option<DiscoveryRequest>,
    pub room: RoomView,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DrawGroup {
    Encounter(SpriteDraw),
    Room,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    pub room: Participation,
    pub sounds: Vec<SoundOffer>,
    pub reply: DiscoveryReply,
    groups: Option<Vec<DrawGroup>>,
}

impl Publication {
    #[must_use]
    pub fn sprites(&self, room: &SpriteDraw) -> Option<SpriteDraw> {
        let mut draw = SpriteDraw::default();
        for group in self.groups.as_ref()? {
            let figures = match group {
                DrawGroup::Encounter(figures) => figures,
                DrawGroup::Room => room,
            };
            draw.pieces.extend_from_slice(&figures.pieces);
        }
        Some(draw)
    }
}
