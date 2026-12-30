use super::{
    compare::Observation,
    data_failure,
    index::{Borrowed, Case, NativeProjection, Start, is_fixture_component, is_pinned_directory},
    movement,
    result::Outcome,
};
use crate::{lock::Sha256, source};
use game::production::{Bus, MovementFrame, Production, ProductionFault};
use player::movement::{Refused, Unmoved};
use std::path::{Path, PathBuf};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct Coordinates {
    pub video_frame: u64,
    pub source_start_index: u64,
    pub source_completion_index: u64,
}

fn projection(case: &Case<Borrowed>) -> Option<&NativeProjection> {
    let projection = case.expectations.projection.as_ref()?;
    if is_pinned_directory(&projection.directory, &projection.sha256)
        && is_fixture_component(&projection.member)
    {
        Some(projection)
    } else {
        None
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
    projection: NativeProjection,
    work_root: PathBuf,
}

pub(crate) fn pinned(root: &Path, pins: &str, name: &str) -> Result<Vec<u8>, Outcome> {
    let wanted = pins
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|&(_, path)| path == name)
        .map(|(hash, _)| hash)
        .ok_or_else(|| data_failure(None, "native search member declaration"))?;
    let bytes = std::fs::read(root.join(name))
        .map_err(|_| data_failure(None, "native search member file"))?;
    if Sha256::try_from(wanted).ok() == Some(Sha256::of(&bytes)) {
        Ok(bytes)
    } else {
        Err(data_failure(None, "native search member pin"))
    }
}

fn admission_pin(sha256: &str, pins: &[u8]) -> Result<(), Outcome> {
    if Sha256::try_from(sha256).ok() == Some(Sha256::of(pins)) {
        Ok(())
    } else {
        Err(data_failure(None, "native search admission pin"))
    }
}

pub(crate) struct Admission {
    pub input: Inputs,
    pub expected: Expected,
}

pub(crate) fn load(case: &Case<Borrowed>, sources: &super::Sources) -> Result<Admission, Outcome> {
    let bad = || data_failure(None, "native search packet declaration");
    let Start::NativeOpportunity {
        path,
        sha256,
        video_frame,
        source_start_index,
        source_completion_index,
    } = case.start.clone()
    else {
        return Err(bad());
    };
    let projection = projection(case).ok_or_else(bad)?;
    let coordinates = Coordinates {
        video_frame,
        source_start_index,
        source_completion_index,
    };
    let input_root = sources.native.join(path);
    let root = input_root.as_path();
    let projection_root = if sources.native.as_os_str().is_empty() {
        root.parent().unwrap_or(root)
    } else {
        sources.native.as_path()
    };
    let pins_text = pinned_manifest(root, &sha256)?;
    check_inventory(root, &pins_text, coordinates)?;
    Ok(Admission {
        input: admitted_inputs(root, &pins_text, sources, coordinates.video_frame)?,
        expected: Expected {
            coordinates,
            projection: projection.clone(),
            work_root: projection_root.join(&projection.directory),
        },
    })
}

fn pinned_manifest(root: &Path, sha256: &str) -> Result<String, Outcome> {
    let pins = std::fs::read(root.join("packet-pins.txt"))
        .map_err(|_| data_failure(None, "native search packet manifest"))?;
    admission_pin(sha256, &pins)?;
    String::from_utf8(pins).map_err(|_| data_failure(None, "native search manifest encoding"))
}

fn check_inventory(root: &Path, pins_text: &str, coordinates: Coordinates) -> Result<(), Outcome> {
    let inventory = pinned(root, pins_text, "input-inventory.toml")?;
    let parsed_inventory: Inventory = std::str::from_utf8(&inventory)
        .ok()
        .and_then(|s| toml::from_str(s).ok())
        .ok_or_else(|| data_failure(None, "native search input inventory"))?;
    if parsed_inventory.source_start_index != coordinates.source_start_index
        || parsed_inventory.source_completion_index != coordinates.source_completion_index
    {
        Err(data_failure(None, "native search input coordinates"))
    } else {
        Ok(())
    }
}

fn admitted_inputs(
    root: &Path,
    pins_text: &str,
    sources: &super::Sources,
    video_frame: u64,
) -> Result<Inputs, Outcome> {
    let Images {
        frame,
        world,
        seed: seed_bytes,
    } = images(root, pins_text)?;
    let width = source::ROOM_BLOCK_WIDTH
        .read(&world)
        .map_err(|_| data_failure(None, "native search width"))?;
    let height = source::ROOM_BLOCK_HEIGHT
        .read(&world)
        .map_err(|_| data_failure(None, "native search height"))?;
    let content = super::ordinary::Content::load(&sources.rom)?;
    let seed = movement::seed(&seed_bytes)?;
    let input = movement::input_at(&frame, &world, seed.pose, &content)?;
    let cells = input.world.cells();
    if u16::from(cells.width()) != width || cells.height() != usize::from(height) {
        Err(data_failure(None, "native search admitted grid"))
    } else {
        Ok(Inputs {
            seed,
            content,
            input,
            video_frame,
        })
    }
}

struct Images {
    frame: Vec<u8>,
    world: Vec<u8>,
    seed: Vec<u8>,
}

fn images(root: &Path, pins: &str) -> Result<Images, Outcome> {
    let frame = pinned(root, pins, "inputs/frame.bin")?;
    let world = pinned(root, pins, "inputs/world.bin")?;
    let seed_bytes = pinned(root, pins, "inputs/seed.bin")?;
    if [frame.len(), world.len(), seed_bytes.len()] == [131_072; 3] {
        Ok(Images {
            frame,
            world,
            seed: seed_bytes,
        })
    } else {
        Err(data_failure(None, "native search complete images"))
    }
}

impl Inputs {
    #[cfg(test)]
    fn in_world(self, world: game::production::world::MovementWorld) -> Self {
        Self {
            input: self.input.in_world(world),
            ..self
        }
    }

    pub(crate) fn advance(&self, production: &mut Production, cut: u64) -> Result<Bus, Outcome> {
        if cut == self.video_frame {
            self.advance_scheduled(production, cut)
        } else {
            Err(data_failure(
                Some(cut),
                "native search opportunity schedule",
            ))
        }
    }

    fn advance_scheduled(&self, production: &mut Production, cut: u64) -> Result<Bus, Outcome> {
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
        production.commit(candidate);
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
