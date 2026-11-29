//! Independently admitted within-video movement inputs and the cells the step touched.

use super::{compare::Observation, data_failure, movement, result::Outcome};
use crate::{lock::Sha256, source};
use game::production::{AdvanceInput, Production, ProductionOutputs};
use game::state::owned::OwnedState;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};
use types::{Block, Cell, Hitbox, Way, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub(super) struct Coordinates {
    pub video_frame: u64,
    pub source_start_index: u64,
    pub source_completion_index: u64,
}

impl super::index::Start {
    pub(super) fn native_opportunity(&self) -> Option<(&Path, &str, Coordinates)> {
        let Self::NativeOpportunity {
            path,
            sha256,
            video_frame,
            source_start_index,
            source_completion_index,
        } = self
        else {
            return None;
        };
        let coordinates = Coordinates {
            video_frame: *video_frame,
            source_start_index: *source_start_index,
            source_completion_index: *source_completion_index,
        };
        Some((path, sha256, coordinates))
    }
}

pub(super) struct Packet<'a> {
    path: &'a Path,
    sha256: &'a str,
    coordinates: Coordinates,
    projection: &'a super::index::NativeProjection,
}

impl<'a> Packet<'a> {
    pub fn for_case(case: &'a super::index::Case) -> Option<Self> {
        use super::index::{fixture_component, pinned_directory};
        let (path, sha256, coordinates) = case.start.native_opportunity()?;
        let projection = case.expectations.projection.as_ref()?;
        (pinned_directory(&projection.directory, &projection.sha256)
            && fixture_component(&projection.member))
        .then_some(Self {
            path,
            sha256,
            coordinates,
            projection,
        })
    }
}

#[derive(serde::Deserialize)]
struct Inventory {
    source_start_index: u64,
    source_completion_index: u64,
}

pub(super) struct Inputs {
    pub seed: samus_movement::Samus,
    pub content: movement::Content,
    input: movement::Input,
    video_frame: u64,
    width: u16,
    height: u16,
}

pub(super) struct Expected {
    coordinates: Coordinates,
    projection: super::index::NativeProjection,
    work_root: PathBuf,
}

pub(super) fn pinned(root: &Path, pins: &str, name: &str) -> Result<Vec<u8>, Outcome> {
    let wanted = pins
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find_map(|(hash, path)| (path == name).then_some(hash))
        .ok_or_else(|| data_failure(None, "native search member declaration"))?;
    let bytes = std::fs::read(root.join(name))
        .map_err(|_| data_failure(None, "native search member file"))?;
    if Sha256::try_from(wanted).ok() != Some(Sha256::of(&bytes)) {
        return Err(data_failure(None, "native search member pin"));
    }
    Ok(bytes)
}

pub(super) fn load(
    case: &super::index::Case,
    sources: &super::Sources,
) -> Result<(Inputs, Expected), Outcome> {
    let packet = Packet::for_case(case)
        .ok_or_else(|| data_failure(None, "native search packet declaration"))?;
    let input_root = sources.native.join(packet.path);
    let root = input_root.as_path();
    let projection_root = if sources.native.as_os_str().is_empty() {
        root.parent().unwrap_or(root)
    } else {
        sources.native.as_path()
    };
    let pins = std::fs::read(root.join("packet-pins.txt"))
        .map_err(|_| data_failure(None, "native search packet manifest"))?;
    if Sha256::try_from(packet.sha256).ok() != Some(Sha256::of(&pins)) {
        return Err(data_failure(None, "native search admission pin"));
    }
    let pins = String::from_utf8(pins)
        .map_err(|_| data_failure(None, "native search manifest encoding"))?;
    let inventory = pinned(root, &pins, "input-inventory.toml")?;
    let inventory: Inventory = std::str::from_utf8(&inventory)
        .ok()
        .and_then(|s| toml::from_str(s).ok())
        .ok_or_else(|| data_failure(None, "native search input inventory"))?;
    if inventory.source_start_index != packet.coordinates.source_start_index
        || inventory.source_completion_index != packet.coordinates.source_completion_index
    {
        return Err(data_failure(None, "native search input coordinates"));
    }
    // These exact images have independent full-snapshot association and writer closure.
    // Expected files are deliberately unopened until after production has advanced.
    let frame = pinned(root, &pins, "inputs/frame.bin")?;
    let world = pinned(root, &pins, "inputs/world.bin")?;
    let seed_bytes = pinned(root, &pins, "inputs/seed.bin")?;
    if [frame.len(), world.len(), seed_bytes.len()] != [131_072; 3] {
        return Err(data_failure(None, "native search complete images"));
    }
    let width = source::ROOM_WIDTH_IN_BLOCKS
        .read(&world)
        .map_err(|_| data_failure(None, "native search width"))?;
    let height = source::ROOM_HEIGHT_IN_BLOCKS
        .read(&world)
        .map_err(|_| data_failure(None, "native search height"))?;
    let content = movement::Content::load(&sources.rom)?;
    let seed = movement::seed(&seed_bytes)?;
    // Reject unavailable typed dependencies at admission without executing gameplay.
    let input = movement::input_at(&frame, &world, seed.pose, &content)?;
    Ok((
        Inputs {
            seed,
            content,
            input,
            video_frame: packet.coordinates.video_frame,
            width,
            height,
        },
        Expected {
            coordinates: packet.coordinates,
            projection: packet.projection.clone(),
            work_root: projection_root.join(&packet.projection.directory),
        },
    ))
}

struct Guard<'a> {
    world: game::production::world::Asking<'a>,
    width: u16,
    height: u16,
    outside: RefCell<Option<Cell>>,
}
impl Guard<'_> {
    fn qualify(&self, at: Cell) {
        if (at.x >= self.width || at.y >= self.height) && self.outside.borrow().is_none() {
            *self.outside.borrow_mut() = Some(at);
        }
    }
}
impl World for Guard<'_> {
    fn block(&self, at: Cell) -> Block {
        self.qualify(at);
        self.world.block(at)
    }
    fn lets_through(&self, at: Cell, way: Way) -> bool {
        self.qualify(at);
        self.world.lets_through(at, way)
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        self.world.solid_enemies()
    }
}

impl Inputs {
    pub fn advance(
        &self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        if cut != self.video_frame {
            return Err(data_failure(
                Some(cut),
                "native search opportunity schedule",
            ));
        }
        let OwnedState::Movement(state) = production.state() else {
            return Err(data_failure(Some(cut), "native search owned scope"));
        };
        let initial_pose = state.0.pose;
        let inputs = &self.input;
        let guard = Guard {
            world: inputs.world.asking(),
            width: self.width,
            height: self.height,
            outside: RefCell::new(None),
        };
        // World cannot return a typed refusal. Keep the entire production candidate private
        // until every actual query is admitted, committing state and complete outputs together.
        let mut candidate = production.clone();
        let outputs = candidate
            .advance(AdvanceInput::Movement {
                inputs: inputs.stimuli(),
                world: &guard,
            })
            .map_err(|fault| {
                movement::advance_failure(cut, initial_pose, "native search body content", fault)
            })?;
        if guard.outside.borrow().is_some() {
            return Err(Outcome::Unsupported {
                cut: Some(cut),
                dependency: "native movement query outside independently admitted grid".to_owned(),
            });
        }
        movement::answered(cut, &guard.world)?;
        *production = candidate;
        Ok(outputs)
    }
}

impl Expected {
    pub fn read(&self, cut: u64) -> Result<Vec<Observation>, Outcome> {
        if cut != self.coordinates.video_frame {
            return Err(data_failure(
                Some(cut),
                "native search expectation opportunity",
            ));
        }
        super::touched_cells::expected(&self.work_root, &self.projection, self.coordinates)
    }
}

#[cfg(test)]
mod tests;
