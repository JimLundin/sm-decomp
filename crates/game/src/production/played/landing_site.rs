use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use data::assets::landing_site::Graphics;
use data::map::MapCells;
pub use data::room::Area;
use enum_map::EnumMap;
use rooms::landing_load::{
    Acceptance, Bytes, Colours, Display, Drain, LandingContent, LandingLoadState, MAP_CELLS,
    MapAvailability, Opening, PreparedMap, RoomEntrance, Rules, Selection,
};
use shared_random::RandomSequence;
use types::NamedStart;

use super::zebes::Flow;
use crate::exact::encode::{colours, display, room, tiles};
use crate::state::video::Video;
pub use rooms::landing_load::LoadPhase;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExploredMap {
    pub cells: MapCells,
    pub available: MapAvailability,
}

impl Default for ExploredMap {
    fn default() -> Self {
        Self {
            cells: MapCells::default(),
            available: MapAvailability::Unmapped,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaMaps {
    pub active: ExploredMap,
    pub crateria: ExploredMap,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ShadowTilemaps {
    pub bg1: Vec<u16>,
    pub bg2: Vec<u16>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    Carried,
    LandingSite,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    pub area: Area,
    pub maps: AreaMaps,
    pub shadow: ShadowTilemaps,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Begun {
    pub load: LandingLoadState,
    pub crateria: ExploredMap,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Pending(Box<Carried>),
    Begun(Box<Begun>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Hold,
    Open(Bytes),
    Transfer(Bytes),
    Drain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Work,
    Content,
    SpriteContent,
    Carried,
}

pub(super) struct Loader<'a> {
    pub random: &'a mut RandomSequence,
    pub video: &'a mut Video,
    pub content: &'a Graphics,
}

impl State {
    #[must_use]
    pub fn new(area: Area, maps: AreaMaps, shadow: ShadowTilemaps) -> Self {
        Self::Pending(Box::new(Carried { area, maps, shadow }))
    }

    pub(super) fn advance(
        &mut self,
        destination: NamedStart,
        loader: Loader<'_>,
        work: Work,
    ) -> Result<(), Fault> {
        match work {
            Work::Hold => Ok(()),
            Work::Open(bytes) => self.open(destination, loader, bytes),
            Work::Transfer(bytes) => progress(
                &mut self.begun()?.load,
                &model_content(loader.content)?,
                bytes,
            ),
            Work::Drain => match rooms::landing_load::drain(&mut self.begun()?.load) {
                Drain::Ready => Ok(()),
                Drain::Refused => Err(Fault::Work),
            },
        }
    }

    fn begun(&mut self) -> Result<&mut Begun, Fault> {
        let Self::Begun(begun) = self else {
            return Err(Fault::Work);
        };
        Ok(begun)
    }

    fn open(
        &mut self,
        destination: NamedStart,
        loader: Loader<'_>,
        bytes: Bytes,
    ) -> Result<(), Fault> {
        let Loader {
            random,
            video,
            content,
        } = loader;
        content.validate().map_err(|_| Fault::Content)?;
        let supplied = model_content(content)?;
        let Begun { mut load, crateria } = self.current_load(destination, video)?;
        let stored = stored(&crateria);
        let Opening::Began { hud, view } =
            rooms::landing_load::open(&mut load, &Rules::reference(), &supplied, &stored)
        else {
            return Err(Fault::Work);
        };
        in_crateria(&load)?;
        let background = landing_background(content, hud)?;
        progress(&mut load, &supplied, bytes)?;
        let mut live = video.committed;
        let mut next = video.batch.registers;
        let display =
            display::write_landing(&mut live, &mut next, view).map_err(|_| Fault::Carried)?;
        let fixed = queued_fixed(&load, video)?;
        let _ = shared_random::advance_random(random);
        video.install_landing_display(landing_registers(live, fixed), next);
        background.install(video, display::RoomDisplay::Encode);
        *self = Self::Begun(Box::new(Begun {
            load: LandingLoadState { display, ..load },
            crateria,
        }));
        Ok(())
    }

    fn current_load(&self, destination: NamedStart, video: &Video) -> Result<Begun, Fault> {
        match self {
            Self::Pending(carried) => Ok(Begun {
                load: pending(carried, destination, video)?,
                crateria: carried.maps.crateria,
            }),
            Self::Begun(begun) => Ok(Begun {
                load: begun.load.clone(),
                crateria: begun.crateria,
            }),
        }
    }

    #[must_use]
    pub fn area(&self) -> Area {
        match self {
            Self::Pending(carried) => carried.area,
            Self::Begun(begun) => Area::from(begun.load.selection.area),
        }
    }

    #[must_use]
    pub const fn entrance(&self) -> Entrance {
        match self {
            Self::Begun(begun) => match begun.load.selection.entrance {
                RoomEntrance::LandingSite => Entrance::LandingSite,
                RoomEntrance::CeresShaft => Entrance::Carried,
            },
            Self::Pending(_) => Entrance::Carried,
        }
    }

    #[must_use]
    pub fn maps(&self) -> Option<AreaMaps> {
        match self {
            Self::Pending(carried) => Some(carried.maps),
            Self::Begun(begun) => {
                let explored = &begun.load.explored;
                Some(AreaMaps {
                    active: ExploredMap {
                        cells: tiles::map_cells(&explored.explored)?,
                        available: explored.available,
                    },
                    crateria: begun.crateria,
                })
            }
        }
    }

    #[must_use]
    pub fn shadow(&self) -> ShadowTilemaps {
        match self {
            Self::Pending(carried) => carried.shadow.clone(),
            Self::Begun(begun) => ShadowTilemaps {
                bg1: words(&begun.load.first_map),
                bg2: words(&begun.load.second_map),
            },
        }
    }

    pub const fn pending_shadow(&mut self) -> Option<&mut ShadowTilemaps> {
        match self {
            Self::Pending(carried) => Some(&mut carried.shadow),
            Self::Begun(_) => None,
        }
    }

    #[must_use]
    pub const fn has_maps(&self) -> bool {
        !matches!(
            self,
            Self::Pending(carried)
                if carried.shadow.bg1.len() != MAP_CELLS || carried.shadow.bg2.len() != MAP_CELLS
        )
    }

    #[must_use]
    pub const fn phase(&self) -> LoadPhase {
        match self {
            Self::Pending(_) => LoadPhase::Pending,
            Self::Begun(begun) => begun.load.phase,
        }
    }
}

fn progress(
    load: &mut LandingLoadState,
    content: &LandingContent,
    bytes: Bytes,
) -> Result<(), Fault> {
    match rooms::landing_load::accept(load, content, bytes) {
        Ok(Acceptance::Accepted) => Ok(()),
        Ok(Acceptance::Refused) => Err(Fault::Work),
        Err(rooms::landing_load::Unsupported::UnreadableSprites) => Err(Fault::SpriteContent),
    }
}

fn model_content(content: &Graphics) -> Result<LandingContent, Fault> {
    let fills = content.fills;
    let words = content
        .sprites
        .as_slice()
        .len()
        .checked_mul(crate::exact::art::TILE_WORDS)
        .ok_or(Fault::Content)?;
    Ok(LandingContent {
        lengths: EnumMap::from_array([
            room::StandardBackground::byte_len(&content.background).ok_or(Fault::Content)?,
            Bytes(u32::from(room::STANDARD_OBJECT_LENGTH)),
        ]),
        readable_sprites: tiles::word_bytes(words).ok_or(Fault::Content)?,
        fills: EnumMap::from_array([fills.top_band, fills.first_blank, fills.second_blank]),
    })
}

fn in_crateria(load: &LandingLoadState) -> Result<(), Fault> {
    if load.selection.area == types::Area::Crateria {
        Ok(())
    } else {
        Err(Fault::Carried)
    }
}

fn landing_background(
    content: &Graphics,
    hud: rooms::landing_load::Upload,
) -> Result<room::StandardBackground, Fault> {
    room::StandardBackground::prepare(
        &content.background,
        tiles::upload_page(hud.destination),
        hud.accepted,
    )
    .ok_or(Fault::Content)
}

fn queued_fixed(
    load: &LandingLoadState,
    video: &Video,
) -> Result<crate::state::video::FixedColour, Fault> {
    let fixed = colours::fixed(load.colours.backdrop);
    if colours::queued(fixed, video.batch.fixed_colour) == Ok(load.colours.queued) {
        Ok(fixed)
    } else {
        Err(Fault::Carried)
    }
}

const fn landing_registers(
    live: crate::state::video::Registers,
    fixed: crate::state::video::FixedColour,
) -> crate::state::video::Registers {
    let colour_math = live.colour_math;
    crate::state::video::Registers {
        colour_math: crate::state::video::ColourMath {
            fixed,
            ..colour_math
        },
        ..live
    }
}

fn pending(
    carried: &Carried,
    destination: NamedStart,
    video: &Video,
) -> Result<LandingLoadState, Fault> {
    let fixed = video.committed.colour_math.fixed;
    let loading = display::landing(rooms::landing_load::LandingView::Loading);
    Ok(LandingLoadState {
        destination,
        phase: LoadPhase::Pending,
        selection: Selection {
            area: types::Area::try_from(carried.area).map_err(|_| Fault::Carried)?,
            entrance: RoomEntrance::CeresShaft,
        },
        explored: explored(&carried.maps.active),
        finished: Vec::new(),
        first_map: prepared(&carried.shadow.bg1).ok_or(Fault::Carried)?,
        second_map: prepared(&carried.shadow.bg2).ok_or(Fault::Carried)?,
        display: Display {
            live: loading,
            next: loading,
        },
        colours: Colours {
            backdrop: colours::colour(fixed),
            queued: colours::queued(fixed, video.batch.fixed_colour)
                .map_err(|colours::ColourWriteFault::Partial| Fault::Carried)?,
        },
    })
}

fn stored(crateria: &ExploredMap) -> EnumMap<types::Area, rooms::landing_load::ExploredMap> {
    EnumMap::from_fn(|area| {
        if area == types::Area::Crateria {
            explored(crateria)
        } else {
            rooms::landing_load::ExploredMap {
                explored: BTreeSet::new(),
                available: rooms::landing_load::MapAvailability::Unmapped,
            }
        }
    })
}

fn explored(map: &ExploredMap) -> rooms::landing_load::ExploredMap {
    rooms::landing_load::ExploredMap {
        explored: tiles::map_squares(&map.cells),
        available: map.available,
    }
}

fn prepared(words: &[u16]) -> Option<PreparedMap> {
    PreparedMap::new(
        words
            .iter()
            .map(|&word| tiles::map_word_cell(word))
            .collect::<Option<Vec<rooms::landing_load::MapCell>>>()?,
    )
}

fn words(map: &PreparedMap) -> Vec<u16> {
    map.cells()
        .iter()
        .map(|&cell| tiles::map_cell_word(cell))
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub flow: Flow,
    pub loader: State,
    pub health: player::health::State,
    pub placement: Placement,
    pub entry_door: Option<types::DoorwayId>,
    pub previous_entrance: u16,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub room: rooms::loader::RoomId,
    pub camera: [u16; 2],
    pub samus: [u16; 2],
}

impl Run {
    pub(in crate::production) fn advance(
        &mut self,
        super::frame::Screen { video, clock }: super::frame::Screen<'_>,
        content: &Graphics,
        work: Work,
    ) -> Result<(), Fault> {
        let Flow::Loading(NamedStart::LandingSite) = self.flow else {
            return Err(Fault::Work);
        };
        self.loader.advance(
            NamedStart::LandingSite,
            Loader {
                random: &mut clock.random,
                video,
                content,
            },
            work,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
