use super::{compare::Observation, data_failure, movement, result::Outcome};
use crate::{lock::Sha256, source};
use game::production::{MovementFrame, Production, ProductionFault, ProductionOutputs};
use player::movement::{Refused, Unmoved};
use std::path::{Path, PathBuf};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct Coordinates {
    pub video_frame: u64,
    pub source_start_index: u64,
    pub source_completion_index: u64,
}

impl super::index::Start {
    fn native_opportunity(&self) -> Option<(&Path, &str, Coordinates)> {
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

pub(crate) struct Packet<'a> {
    path: &'a Path,
    sha256: &'a str,
    coordinates: Coordinates,
    projection: &'a super::index::NativeProjection,
}

impl<'a> Packet<'a> {
    pub(crate) fn for_case(case: &'a super::index::Case) -> Option<Self> {
        use super::index::{fixture_component, pinned_directory};
        let (path, sha256, coordinates) = case.start.native_opportunity()?;
        let projection = case.expectations.projection.as_ref()?;
        if !pinned_directory(&projection.directory, &projection.sha256)
            || !fixture_component(&projection.member)
        {
            None
        } else {
            Some(Self {
                path,
                sha256,
                coordinates,
                projection,
            })
        }
    }
}

#[derive(serde::Deserialize)]
struct Inventory {
    source_start_index: u64,
    source_completion_index: u64,
}

pub(crate) struct Inputs {
    pub seed: player::movement::Samus,
    pub content: super::ordinary::Content,
    input: movement::Input,
    video_frame: u64,
}

pub(crate) struct Expected {
    coordinates: Coordinates,
    projection: super::index::NativeProjection,
    work_root: PathBuf,
}

pub(crate) fn pinned(root: &Path, pins: &str, name: &str) -> Result<Vec<u8>, Outcome> {
    let wanted = pins
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, path)| *path == name)
        .map(|(hash, _)| hash)
        .ok_or_else(|| data_failure(None, "native search member declaration"))?;
    let bytes = std::fs::read(root.join(name))
        .map_err(|_| data_failure(None, "native search member file"))?;
    if Sha256::try_from(wanted).ok() != Some(Sha256::of(&bytes)) {
        return Err(data_failure(None, "native search member pin"));
    }
    Ok(bytes)
}

pub(crate) fn load(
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
    let pins_text = String::from_utf8(pins)
        .map_err(|_| data_failure(None, "native search manifest encoding"))?;
    let inventory = pinned(root, &pins_text, "input-inventory.toml")?;
    let parsed_inventory: Inventory = std::str::from_utf8(&inventory)
        .ok()
        .and_then(|s| toml::from_str(s).ok())
        .ok_or_else(|| data_failure(None, "native search input inventory"))?;
    if parsed_inventory.source_start_index != packet.coordinates.source_start_index
        || parsed_inventory.source_completion_index != packet.coordinates.source_completion_index
    {
        return Err(data_failure(None, "native search input coordinates"));
    }
    let frame = pinned(root, &pins_text, "inputs/frame.bin")?;
    let world = pinned(root, &pins_text, "inputs/world.bin")?;
    let seed_bytes = pinned(root, &pins_text, "inputs/seed.bin")?;
    if [frame.len(), world.len(), seed_bytes.len()] != [131_072; 3] {
        return Err(data_failure(None, "native search complete images"));
    }
    let width = source::ROOM_WIDTH_IN_BLOCKS
        .read(&world)
        .map_err(|_| data_failure(None, "native search width"))?;
    let height = source::ROOM_HEIGHT_IN_BLOCKS
        .read(&world)
        .map_err(|_| data_failure(None, "native search height"))?;
    let content = super::ordinary::Content::load(&sources.rom)?;
    let seed = movement::seed(&seed_bytes)?;
    let input = movement::input_at(&frame, &world, seed.pose, &content)?;
    let cells = input.world.cells();
    if u16::from(cells.width()) != width || cells.height() != usize::from(height) {
        return Err(data_failure(None, "native search admitted grid"));
    }
    Ok((
        Inputs {
            seed,
            content,
            input,
            video_frame: packet.coordinates.video_frame,
        },
        Expected {
            coordinates: packet.coordinates,
            projection: packet.projection.clone(),
            work_root: projection_root.join(&packet.projection.directory),
        },
    ))
}

impl Inputs {
    pub(crate) fn advance(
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
        let Some(state) = production.world().movement.as_ref() else {
            return Err(data_failure(Some(cut), "native search owned scope"));
        };
        let initial_pose = state.pose;
        let inputs = &self.input;
        let mut candidate = production.clone();
        let outputs = candidate
            .advance(
                MovementFrame {
                    inputs: inputs.stimuli(),
                    world: &inputs.world,
                }
                .into(),
            )
            .map_err(|fault| advance_failure(cut, initial_pose, fault))?;
        *production = candidate;
        Ok(outputs)
    }
}

fn advance_failure(cut: u64, initial_pose: player::pose::Pose, fault: ProductionFault) -> Outcome {
    if matches!(
        fault,
        ProductionFault::Movement(Unmoved::Refused(Refused {
            reason: tilemap::MotionRefusal::Outside,
            ..
        }))
    ) {
        Outcome::Unsupported {
            cut: Some(cut),
            dependency: "native movement query outside independently admitted grid".to_owned(),
        }
    } else {
        movement::advance_failure(cut, initial_pose, "native search body content", fault)
    }
}

impl Expected {
    pub(crate) fn read(&self, cut: u64) -> Result<Vec<Observation>, Outcome> {
        if cut == self.coordinates.video_frame {
            super::touched_cells::expected(&self.work_root, &self.projection, self.coordinates)
        } else {
            Err(data_failure(
                Some(cut),
                "native search expectation opportunity",
            ))
        }
    }
}

#[cfg(test)]
mod tests;
