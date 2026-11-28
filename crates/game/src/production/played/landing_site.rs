//! The Landing Site load's adapter to the world-landing-load model.
//!
//! The model decides the load. This file supplies its receipts and content, and carries out its
//! uploads and display settings in the console's layout.

use std::collections::BTreeSet;

use canonical::Canonical;
use canonical::model::{Model, Pinned, Unencodable, Unpinned};
use data::assets::landing_site::Graphics;
use data::map::MapCells;
pub use data::room::Area;
use enum_map::EnumMap;
use types::RandomSequence;
use types::landing_load::{
    Bytes, Colours, Destination, Display, ExploredMap as ModelMap, LandingLoadState, LoadPhase,
    MAP_CELLS, MapAvailability, PreparedMap, RoomEntrance, Selection, UploadContent,
};
use world_landing_load::{LandingContent, Opening, Progress, Rules};

use super::zebes::{Flow, LoadDestination};
use crate::commit::{VRAM_CHANNEL, write_words};
use crate::exact::direct_dma::{self, Transfer};
use crate::exact::landing_load;
use crate::state::video::{Registers, SpriteCount, Video};

/// The world-landing-load model's State in the engine's.
///
/// Its shape can't be traced yet: the tracer reads a sequence as one element, and a prepared map
/// holds exactly 1,024 cells. [`validate_pin`] accepts that one declared gap and nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadPin;

impl Pinned for LoadPin {
    type State = LandingLoadState;
    const NAME: &'static str = "production-world-landing-load";
    /// No shape: [`UNTRACED`] is declared instead, until the State can be traced.
    const SHAPE: u64 = 0;
}

/// Why [`LoadPin`]'s shape can't be traced: the prepared map's own refusal of a one-cell map.
pub const UNTRACED: &str = "a prepared map holds 1,024 cells";

/// Hold [`LoadPin`] to its shape, or to the declared [`UNTRACED`] gap. Once the State traces,
/// the zero shape no longer holds and admission refuses until the pin moves.
///
/// # Errors
/// [`Unpinned`] when the State traces to another shape, or fails to trace another way.
pub fn validate_pin() -> Result<(), Unpinned> {
    match canonical::model::trace_shape::<LoadPin>() {
        Err(Unencodable::Custom(why)) if why == UNTRACED => Ok(()),
        _ => canonical::model::pin_holds::<LoadPin>(),
    }
}

/// Cells and map-station availability remembered for one area.
#[derive(Canonical, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExploredMap {
    /// Explored map cells.
    pub cells: MapCells,
    /// Map-station data is available.
    pub available: bool,
}

/// The active map and the stored map this entrance selects.
#[derive(Canonical, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaMaps {
    /// Active area's explored map.
    pub active: ExploredMap,
    /// Crateria's stored explored map.
    pub crateria: ExploredMap,
}

/// Prepared gameplay tilemaps in work RAM, as tilemap words.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct ShadowTilemaps {
    /// The first prepared map's 1,024 words, including the last carried word.
    pub bg1: Vec<u16>,
    /// The second prepared map's 1,024 words, including the last carried word.
    pub bg2: Vec<u16>,
}

/// Selected entrance for an opened Landing Site load.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    /// The prior entrance remains selected.
    Carried,
    /// Crateria's cutscene entrance.
    LandingSite,
}

/// Where the load stands, with the sprite upload's byte pipeline.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Flight may still be running, or its destination waiting for a work opening.
    Pending,
    /// The HUD graphics have drained and the sprite upload is in progress.
    Sprites(Transfer),
    /// The sprite upload drained and the next phase can begin.
    Ready,
}

/// CPU video I/O and its carried configuration while loading.
#[derive(Canonical, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VideoControl {
    /// Automatic joypad polling enabled.
    pub auto_read: bool,
    /// NMI, IRQ and HDMA disabled.
    pub interrupts_off: bool,
    /// Fast ROM access enabled.
    pub fast_rom: bool,
}

/// The owners the load reads at its opening, as the departure carries them.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    /// The area of the current room.
    pub area: Area,
    /// The active map and Crateria's stored one.
    pub maps: AreaMaps,
    /// The prepared maps' buffers as the flight left them.
    pub shadow: ShadowTilemaps,
}

/// A load that has begun.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Begun {
    /// The model's complete State.
    pub load: Model<LoadPin>,
    /// Crateria's stored explored map, as its owner supplied it.
    pub crateria: ExploredMap,
    /// The sprite upload's byte pipeline.
    pub transfer: Transfer,
}

/// Complete receiving state, carried across the unfinished work.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The load waits for its work opening.
    Pending(Box<Carried>),
    /// The load has begun.
    Begun(Box<Begun>),
}

/// T1 work and transfer progress available before the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// No additional receiving work reached.
    Hold,
    /// Open work, drain BG3 and advance to the supplied sprite progress.
    Open {
        /// Cumulative accepted sprite bytes.
        accepted: u16,
        /// Whether the read at that offset has already been selected.
        selected: bool,
    },
    /// Advance an already-open sprite transfer.
    Transfer {
        /// Cumulative accepted sprite bytes.
        accepted: u16,
        /// Whether the read at that offset has already been selected. A selected read at the
        /// readable length is past the readable source: the spec's Boundary, `Dma(Source)`.
        selected: bool,
    },
    /// Complete the write still in the DMA pipeline.
    Drain,
}

/// Unavailable loader dependency or inconsistent work receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The model refused the receipt, or it is another destination's.
    Work,
    /// Required video storage or graphics are invalid.
    Content,
    /// The transfer cannot advance within the available source.
    Dma(direct_dma::Fault),
    /// A carried value the model's State can't hold, or a result the console's layout can't.
    Carried,
}

impl State {
    /// Carry the outgoing area, explored map storage and shadow tilemaps.
    #[must_use]
    pub fn new(area: Area, maps: AreaMaps, shadow: ShadowTilemaps) -> Self {
        Self::Pending(Box::new(Carried { area, maps, shadow }))
    }

    /// Dispatch pending work once, or advance an in-flight byte sequence. No NMI commit occurs.
    ///
    /// # Errors
    /// The model's refusals, other destinations and unsupported graphics source reads reject
    /// the receipt; nothing changes.
    pub fn advance(
        &mut self,
        destination: Flow,
        random: &mut RandomSequence,
        video: &mut Video,
        content: &Graphics,
        work: Work,
    ) -> Result<(), Fault> {
        match work {
            Work::Hold => Ok(()),
            Work::Open { accepted, selected } => {
                self.open(destination, random, video, content, (accepted, selected))
            }
            Work::Transfer { accepted, selected } => {
                let Self::Begun(begun) = self else {
                    return Err(Fault::Work);
                };
                let mut load = begun.load.0.clone();
                let mut transfer = begun.transfer;
                let bytes = accepted
                    .checked_sub(transfer.accepted)
                    .ok_or(Fault::Dma(direct_dma::Fault::Position))?;
                progress(&mut load, content, bytes)?;
                transfer
                    .advance(&mut video.memory.vram, &content.sprites, accepted, selected)
                    .map_err(Fault::Dma)?;
                project(video, &transfer);
                begun.load = Model(load);
                begun.transfer = transfer;
                Ok(())
            }
            Work::Drain => {
                let Self::Begun(begun) = self else {
                    return Err(Fault::Work);
                };
                let mut load = begun.load.0.clone();
                if world_landing_load::drain(&mut load) != Progress::Ready {
                    return Err(Fault::Work);
                }
                let mut transfer = begun.transfer;
                transfer.drain(&mut video.memory.vram).map_err(Fault::Dma)?;
                project(video, &transfer);
                begun.load = Model(load);
                begun.transfer = transfer;
                Ok(())
            }
        }
    }

    fn open(
        &mut self,
        destination: Flow,
        random: &mut RandomSequence,
        video: &mut Video,
        content: &Graphics,
        (accepted, selected): (u16, bool),
    ) -> Result<(), Fault> {
        let Flow::Loading(target) = destination else {
            return Err(Fault::Work);
        };
        if content.background.len() != 4096 {
            return Err(Fault::Content);
        }
        let supplied = model_content(content)?;
        let (mut load, crateria) = match self {
            Self::Pending(carried) => (pending(carried, target, video)?, carried.maps.crateria),
            Self::Begun(begun) => (begun.load.0.clone(), begun.crateria),
        };
        let stored = stored(&crateria);
        let Opening::Began { hud } =
            world_landing_load::open(&mut load, &Rules::reference(), &supplied, &stored)
        else {
            return Err(Fault::Work);
        };
        // Only Crateria's stored map is supplied here.
        let LoadPhase::Sprites(upload) = load.phase else {
            return Err(Fault::Carried);
        };
        if load.selection.area != types::Area::Crateria
            || hud.content != UploadContent::HudGraphics
            || upload.content != UploadContent::SpriteGraphics
        {
            return Err(Fault::Carried);
        }
        progress(&mut load, content, accepted)?;
        let mut transfer = Transfer::new(
            content.sprite_source,
            landing_load::page(upload.destination),
            u16::try_from(upload.length.0).map_err(|_| Fault::Carried)?,
        );
        transfer
            .validate(&video.memory.vram, &content.sprites, accepted, selected)
            .map_err(Fault::Dma)?;
        let mut live = video.committed;
        let mut next = video.batch.registers;
        landing_load::encode_display(&mut live, &load.display.live).ok_or(Fault::Carried)?;
        landing_load::encode_display(&mut next, &load.display.next).ok_or(Fault::Carried)?;
        live.colour_math.fixed = landing_load::fixed(load.colours.backdrop);
        // The queued writes apply at the next publication, over the backdrop the model left.
        if landing_load::queued(live.colour_math.fixed, video.batch.fixed_colour)
            != Ok(load.colours.queued)
        {
            return Err(Fault::Carried);
        }

        game_random::advance_random(random);
        video.committed = live;
        video.batch.registers = next;
        video.batch.sprites = SpriteCount(0);
        video.memory.oam.clear_first_position();
        write_words(
            &mut video.memory.vram,
            landing_load::page(hud.destination),
            1,
            content.background.iter().copied(),
        );
        transfer
            .advance(&mut video.memory.vram, &content.sprites, accepted, selected)
            .map_err(Fault::Dma)?;
        project(video, &transfer);
        *self = Self::Begun(Box::new(Begun {
            load: Model(load),
            crateria,
            transfer,
        }));
        Ok(())
    }

    /// The selected area used by the live map.
    #[must_use]
    pub fn area(&self) -> Area {
        match self {
            Self::Pending(carried) => carried.area,
            Self::Begun(begun) => area(begun.load.0.selection.area),
        }
    }

    /// The selection made for the pending room placement.
    #[must_use]
    pub const fn entrance(&self) -> Entrance {
        match self {
            Self::Begun(begun)
                if matches!(begun.load.0.selection.entrance, RoomEntrance::LandingSite) =>
            {
                Entrance::LandingSite
            }
            Self::Pending(_) | Self::Begun(_) => Entrance::Carried,
        }
    }

    /// The active map and Crateria's stored one; none if the active map has a cell past the map.
    #[must_use]
    pub fn maps(&self) -> Option<AreaMaps> {
        match self {
            Self::Pending(carried) => Some(carried.maps),
            Self::Begun(begun) => {
                let explored = &begun.load.0.explored;
                Some(AreaMaps {
                    active: ExploredMap {
                        cells: landing_load::cells(&explored.explored)?,
                        available: explored.availability == MapAvailability::Available,
                    },
                    crateria: begun.crateria,
                })
            }
        }
    }

    /// The prepared maps as tilemap words.
    #[must_use]
    pub fn shadow(&self) -> ShadowTilemaps {
        match self {
            Self::Pending(carried) => carried.shadow.clone(),
            Self::Begun(begun) => ShadowTilemaps {
                bg1: words(&begun.load.0.first_map),
                bg2: words(&begun.load.0.second_map),
            },
        }
    }

    /// The prepared maps' buffers while the load waits; none once it has begun, when the model's
    /// State owns the maps and the flight's drawing into them is refused.
    pub const fn pending_shadow(&mut self) -> Option<&mut ShadowTilemaps> {
        match self {
            Self::Pending(carried) => Some(&mut carried.shadow),
            Self::Begun(_) => None,
        }
    }

    /// Whether the waiting buffers have a prepared map's length; a begun load's always do.
    #[must_use]
    pub const fn holds_maps(&self) -> bool {
        match self {
            Self::Pending(carried) => {
                carried.shadow.bg1.len() == MAP_CELLS && carried.shadow.bg2.len() == MAP_CELLS
            }
            Self::Begun(_) => true,
        }
    }

    /// Where the load stands, with the sprite upload's pipeline.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        match self {
            Self::Pending(_) => Phase::Pending,
            Self::Begun(begun) => match begun.load.0.phase {
                LoadPhase::Pending => Phase::Pending,
                LoadPhase::Sprites(_) => Phase::Sprites(begun.transfer),
                LoadPhase::Ready => Phase::Ready,
            },
        }
    }

    /// The CPU's video I/O: set when the load begins.
    #[must_use]
    pub const fn control(&self) -> VideoControl {
        match self {
            Self::Pending(_) => VideoControl {
                auto_read: false,
                interrupts_off: false,
                fast_rom: false,
            },
            Self::Begun(_) => VideoControl {
                auto_read: true,
                interrupts_off: true,
                fast_rom: true,
            },
        }
    }
}

/// The platform accepted `bytes` more of the sprite upload.
fn progress(load: &mut LandingLoadState, content: &Graphics, bytes: u16) -> Result<(), Fault> {
    match world_landing_load::accept(load, &model_content(content)?, Bytes(u32::from(bytes))) {
        Ok(Progress::Accepted) => Ok(()),
        Ok(Progress::Ready | Progress::Refused) => Err(Fault::Work),
        Err(world_landing_load::Unsupported) => Err(Fault::Dma(direct_dma::Fault::Source)),
    }
}

/// The content the model reads: the uploads' lengths, the readable sprite source and the fills.
fn model_content(content: &Graphics) -> Result<LandingContent, Fault> {
    let tile = |number| types::Picture::new(number).ok_or(Fault::Content);
    let fills = content.fills;
    Ok(LandingContent {
        lengths: EnumMap::from_array([
            landing_load::word_bytes(content.background.len()).ok_or(Fault::Content)?,
            Bytes(u32::from(content.sprite_length)),
        ]),
        readable_sprites: Bytes(u32::try_from(content.sprites.len()).map_err(|_| Fault::Content)?),
        fills: EnumMap::from_array([
            tile(fills.top_band)?,
            tile(fills.first_blank)?,
            tile(fills.second_blank)?,
        ]),
    })
}

/// The model's State before its opening, from the owners the departure carries.
fn pending(
    carried: &Carried,
    target: LoadDestination,
    video: &Video,
) -> Result<LandingLoadState, Fault> {
    let fixed = video.committed.colour_math.fixed;
    Ok(LandingLoadState {
        destination: match target {
            LoadDestination::LandingSite => Destination::LandingSite,
            LoadDestination::CeresStart => Destination::Elsewhere,
        },
        phase: LoadPhase::Pending,
        selection: Selection {
            area: crate::production::room_loading::area(carried.area)
                .map_err(|_| Fault::Carried)?,
            entrance: RoomEntrance::CeresShaft,
        },
        explored: explored(&carried.maps.active),
        finished: Vec::new(),
        first_map: prepared(&carried.shadow.bg1).ok_or(Fault::Carried)?,
        second_map: prepared(&carried.shadow.bg2).ok_or(Fault::Carried)?,
        display: Display {
            live: landing_load::decode_display(&video.committed).ok_or(Fault::Carried)?,
            next: landing_load::decode_display(&video.batch.registers).ok_or(Fault::Carried)?,
        },
        colours: Colours {
            backdrop: landing_load::colour(fixed),
            queued: landing_load::queued(fixed, video.batch.fixed_colour)
                .map_err(|landing_load::PartialWrite| Fault::Carried)?,
        },
    })
}

/// The stored explored maps the model reads: Crateria's as its owner supplied it. No other
/// area's is carried here, so each other area's reads as nothing explored and no map.
fn stored(crateria: &ExploredMap) -> EnumMap<types::Area, ModelMap> {
    EnumMap::from_fn(|area| {
        if area == types::Area::Crateria {
            explored(crateria)
        } else {
            ModelMap {
                explored: BTreeSet::new(),
                availability: MapAvailability::Unavailable,
            }
        }
    })
}

fn explored(map: &ExploredMap) -> ModelMap {
    ModelMap {
        explored: landing_load::squares(&map.cells),
        availability: if map.available {
            MapAvailability::Available
        } else {
            MapAvailability::Unavailable
        },
    }
}

fn prepared(words: &[u16]) -> Option<PreparedMap> {
    PreparedMap::new(
        words
            .iter()
            .map(|&word| landing_load::word_cell(word))
            .collect::<Option<_>>()?,
    )
}

fn words(map: &PreparedMap) -> Vec<u16> {
    map.cells()
        .iter()
        .map(|&cell| landing_load::cell_word(cell))
        .collect()
}

const fn area(area: types::Area) -> Area {
    match area {
        types::Area::Crateria => Area::Crateria,
        types::Area::Brinstar => Area::Brinstar,
        types::Area::Norfair => Area::Norfair,
        types::Area::WreckedShip => Area::WreckedShip,
        types::Area::Maridia => Area::Maridia,
        types::Area::Tourian => Area::Tourian,
        types::Area::Ceres => Area::Ceres,
    }
}

fn project(video: &mut Video, transfer: &Transfer) {
    if let Some(channel) = video.dma.get_mut(VRAM_CHANNEL) {
        transfer.project_channel(channel);
    }
}

/// Carried values selected by the scoped receiving recipe.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The requested load context handed over by the flight.
    pub flow: Flow,
    /// The receiving loader.
    pub loader: State,
    /// Live PPU storage, register mirrors and queued display work.
    pub video: Video,
    /// Most recent display publication from the preceding owner.
    pub publication: Registers,
    /// Shared random sequence at the current work interval.
    pub random: u16,
    /// Finished scheduler work carried from the flight.
    pub finished: u16,
    /// Current whole energy and stored capacity.
    pub energy: [u16; 2],
    /// Current room, door, camera and Samus placement.
    pub placement: Placement,
    /// The flight's affine scroll and matrix mirrors.
    pub affine: [u16; 8],
    /// The entrance selected before the load opens.
    pub previous_entrance: u16,
}

/// Room and player placement that remains in force until later loading.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Room whose state still supplies this placement.
    pub room: data::id::RoomId,
    /// Current doorway.
    pub door: Option<data::id::DoorwayId>,
    /// Camera whole coordinates.
    pub camera: [u16; 2],
    /// Samus's whole coordinates.
    pub samus: [u16; 2],
}

impl Run {
    pub(in crate::production) fn advance(
        &mut self,
        content: &Graphics,
        work: Work,
    ) -> Result<(), Fault> {
        let mut random = RandomSequence {
            number: types::RandomNumber(self.random),
        };
        self.loader
            .advance(self.flow, &mut random, &mut self.video, content, work)?;
        self.random = random.number.0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::video::{ColourWrite, FixedColour};

    #[test]
    fn the_load_shape_is_the_declared_untraced_gap() {
        assert_eq!(
            canonical::model::trace_shape::<LoadPin>(),
            Err(Unencodable::Custom(UNTRACED.to_owned()))
        );
        assert_eq!(validate_pin(), Ok(()));
    }

    #[test]
    fn direct_black_preserves_the_next_nmi_colour_writes() {
        let queued = [ColourWrite(0x25), ColourWrite(0x4c), ColourWrite(0x91)];
        let mut video = Video::default();
        video.committed.colour_math.fixed = FixedColour {
            red: 2,
            green: 3,
            blue: 4,
        };
        video.batch.fixed_colour = queued;
        let mut loader = State::new(
            Area::Ceres,
            AreaMaps::default(),
            ShadowTilemaps {
                bg1: vec![0; 1024],
                bg2: vec![0; 1024],
            },
        );
        let graphics = Graphics {
            background: vec![0; 4096],
            sprites: vec![0],
            sprite_source: data::dma::BusAddress::default(),
            sprite_length: 1,
            fills: data::assets::landing_site::Fills {
                top_band: 0x00f,
                first_blank: 0x06f,
                second_blank: 0,
            },
        };
        let mut random = RandomSequence {
            number: types::RandomNumber(0),
        };
        loader
            .advance(
                Flow::Loading(LoadDestination::LandingSite),
                &mut random,
                &mut video,
                &graphics,
                Work::Open {
                    accepted: 0,
                    selected: false,
                },
            )
            .unwrap();
        assert_eq!(video.committed.colour_math.fixed, FixedColour::default());
        assert_eq!(video.batch.fixed_colour, queued);
        video.commit_registers();
        assert_eq!(
            video.committed.colour_math.fixed,
            FixedColour {
                red: 5,
                green: 12,
                blue: 17
            }
        );
    }
}
