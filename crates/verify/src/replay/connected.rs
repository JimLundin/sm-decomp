use super::compare::{Observation, framed};
use super::{appearance, camera, data_failure, movement, result::Outcome};
use crate::lock::Sha256;
use game::production::played::{CameraFrame, CameraInputs, FrameActivity, Inputs as FrameInputs};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    path: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    cut: u64,
    controller: String,
    motion: String,
    contact: String,
    animation: String,
    pose_update: String,
    clip_initialization: String,
    late_pose: String,
    camera: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    row: String,
    initial_cut: u64,
    last_cut: u64,
    #[serde(rename = "source_v1")]
    _source_v1: String,
    #[serde(rename = "source_v2")]
    _source_v2: String,
    #[serde(rename = "source_v3")]
    _source_v3: String,
    #[serde(rename = "extension")]
    _extension: String,
    opportunity: Vec<Opportunity>,
    file: Vec<File>,
}

pub(crate) struct Content {
    pub movement: movement::Content,
    pub appearance: appearance::Content,
}

#[derive(Clone)]
pub(crate) struct Inputs {
    steps: BTreeMap<u64, FrameInputs>,
    records: BTreeMap<u64, Vec<u8>>,
}

fn word(bytes: &[u8], at: usize) -> Result<u16, Outcome> {
    let raw = bytes
        .get(at..at.saturating_add(2))
        .ok_or_else(|| data_failure(None, "connected current word"))?;
    Ok(u16::from_le_bytes(raw.try_into().map_err(|_| {
        data_failure(None, "connected current word")
    })?))
}

pub(crate) fn camera_room(bytes: &[u8]) -> Result<::camera::Room, Outcome> {
    let run = crate::source::SCROLLS
        .read(bytes)
        .map_err(|_| data_failure(None, "played camera screens"))?
        .iter()
        .map(|value| match value {
            0 => types::ScreenKind::Closed,
            1 => types::ScreenKind::Short,
            _ => types::ScreenKind::Open,
        })
        .collect();
    let size = types::Pair {
        x: usize::from(word(bytes, 0x07a9)?),
        y: usize::from(word(bytes, 0x07ab)?),
    };
    let heights = ::camera::Heights {
        while_not_rising: core::num::Wrapping(word(bytes, 0x07ad)?),
        while_rising: core::num::Wrapping(word(bytes, 0x07af)?),
    };
    ::camera::Room::new(run, size, heights).map_err(|_| data_failure(None, "played camera room"))
}

pub(crate) fn camera_input(bytes: &[u8]) -> Result<CameraInputs, Outcome> {
    let screens = crate::source::SCROLLS
        .read(bytes)
        .map_err(|_| data_failure(None, "connected camera screens"))?
        .iter()
        .map(|value| match value {
            0 => types::ScreenKind::Closed,
            1 => types::ScreenKind::Short,
            _ => types::ScreenKind::Open,
        })
        .collect();
    Ok(CameraInputs {
        screens,
        size: [word(bytes, 0x07a9)?, word(bytes, 0x07ab)?],
        heights: [word(bytes, 0x07ad)?, word(bytes, 0x07af)?],
    })
}

fn lead(bytes: &[u8]) -> Result<::camera::LeadSetting, Outcome> {
    Ok(match word(bytes, 0x0941)? {
        0 => ::camera::LeadSetting::Ahead,
        2 => ::camera::LeadSetting::Near,
        4 => ::camera::LeadSetting::KeepLeft,
        6 => ::camera::LeadSetting::KeepRight,
        _ => return Err(data_failure(None, "connected camera lead")),
    })
}

pub(crate) fn camera_frame(before: &[u8], after: &[u8]) -> Result<CameraFrame, Outcome> {
    let changed = word(before, 0x0941)? != word(after, 0x0941)?;
    let time_stopped = word(after, 0x0a78)? != 0;
    let lead_set = if changed { Some(lead(after)?) } else { None };
    Ok(CameraFrame {
        time_stopped,
        lead_set,
    })
}

fn dry_and_bound(controller: &[u8], animation: &[u8], late: &[u8]) -> Result<(), Outcome> {
    for source in [controller, animation, late] {
        if word(source, 0x09b6)? != 0x8000 {
            return Err(data_failure(None, "connected current run binding"));
        }
    }
    for source in [animation, late] {
        if word(source, 0x0a66)? != 0
            || word(source, 0x0a9c)? != 0
            || word(source, 0x195e)? & 0x8000 == 0
            || word(source, 0x1962)? & 0x8000 == 0
        {
            return Err(data_failure(None, "connected current dry liquid"));
        }
    }
    Ok(())
}

fn step(
    op: &Opportunity,
    files: &BTreeMap<String, Vec<u8>>,
    content: &Content,
) -> Result<FrameInputs, Outcome> {
    let get = |name: &str| {
        files
            .get(name)
            .map(Vec::as_slice)
            .ok_or_else(|| data_failure(None, "connected source member"))
    };
    let controller = get(&op.controller)?;
    let motion = get(&op.motion)?;
    let contact = get(&op.contact)?;
    let animation = get(&op.animation)?;
    let late = get(&op.clip_initialization)?;
    let cam = get(&op.camera)?;
    for source in [
        controller,
        motion,
        contact,
        animation,
        late,
        cam,
        get(&op.pose_update)?,
        get(&op.late_pose)?,
    ] {
        if source.len() != 131_072 {
            return Err(data_failure(None, "complete current source image"));
        }
    }
    dry_and_bound(controller, animation, late)?;
    let borrowed = movement::borrowed(controller, motion, &content.movement)?;
    if borrowed.in_cinematic()
        || borrowed.riding_elevator()
        || word(motion, 0x0998)? != 8
        || word(motion, 0x0a78)? != 0
        || [0x18aa, 0x0a52, 0x0a56, 0x0cf8, 0x07e9]
            .into_iter()
            .any(|at| word(motion, at).ok() != Some(0))
    {
        return Err(data_failure(None, "qualified ordinary current family"));
    }
    if word(motion, 0x09a2)? != word(animation, 0x09a2)?
        || word(motion, 0x09a2)? != word(late, 0x09a2)?
        || word(motion, 0x079b)? != word(cam, 0x079b)?
    {
        return Err(data_failure(None, "connected unselected input lifetime"));
    }
    let activities = appearance::activities(contact)?;
    let (suit, grapple) = appearance::suit_and_grapple(animation)?;
    if activities[player::appearance::Activity::Cinematic] != (word(late, 0x1f51)? != 0) {
        return Err(data_failure(None, "connected cinematic lifetime"));
    }
    Ok(FrameInputs {
        held: borrowed.held,
        pressed: borrowed.pressed,
        items: borrowed.items,
        parity: borrowed.parity,
        energy: appearance::energy(animation)?,
        liquid: player::appearance::Liquid::NONE,
        sounds_waiting: appearance::sounds_waiting(animation)?,
        activities,
        charge: appearance::charge(animation)?,
        suit,
        grapple,
        geometry: borrowed.world,
        camera: camera_input(cam)?,
        camera_frame: camera_frame(motion, cam)?,
        activity: FrameActivity::Inactive,
    })
}

pub(crate) fn seed_inputs(
    seed: &[u8],
    items: types::Set<types::Item>,
    geometry: game::production::world::MovementWorld,
) -> Result<FrameInputs, Outcome> {
    dry_and_bound(seed, seed, seed)?;
    let activities = appearance::activities(seed)?;
    let camera = camera_input(seed)?;
    Ok(AppearanceInputs::seed(seed)?.inputs(HeldTurn {
        energy: appearance::energy(seed)?,
        items,
        activities,
        geometry,
        camera,
        camera_frame: camera_frame(seed, seed)?,
    }))
}

pub(crate) struct HeldTurn {
    pub energy: types::WholeEnergy,
    pub items: types::Set<types::Item>,
    pub activities: types::Set<player::appearance::Activity>,
    pub geometry: game::production::world::MovementWorld,
    pub camera: CameraInputs,
    pub camera_frame: CameraFrame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AppearanceInputs {
    pub(crate) waiting: player::appearance::SoundsWaiting,
    pub(crate) charge: player::appearance::Charge,
    pub(crate) suit: player::appearance::Suit,
    pub(crate) grapple: player::appearance::GrappleActivity,
}

impl AppearanceInputs {
    pub(crate) fn seed(wram: &[u8]) -> Result<Self, Outcome> {
        let (suit, grapple) = appearance::suit_and_grapple(wram)?;
        Ok(Self {
            waiting: appearance::sounds_waiting(wram)?,
            charge: appearance::charge(wram)?,
            suit,
            grapple,
        })
    }

    pub(crate) fn inputs(self, held: HeldTurn) -> FrameInputs {
        let HeldTurn {
            energy,
            items,
            activities,
            geometry,
            camera,
            camera_frame,
        } = held;
        FrameInputs {
            held: types::Buttons::default(),
            pressed: types::Buttons::default(),
            items,
            parity: types::Parity::Even,
            energy,
            liquid: player::appearance::Liquid::NONE,
            sounds_waiting: self.waiting,
            activities,
            charge: self.charge,
            suit: self.suit,
            grapple: self.grapple,
            geometry,
            camera,
            camera_frame,
            activity: FrameActivity::Inactive,
        }
    }
}

impl Inputs {
    pub fn load(
        native: &Path,
        packet: &super::index::ConnectedPacket,
        content: &Content,
    ) -> Result<Self, Outcome> {
        let root = native.join(&packet.directory);
        let raw = std::fs::read(root.join("manifest.toml"))
            .map_err(|_| data_failure(None, "connected input manifest"))?;
        if Sha256::try_from(packet.sha256.as_str()).ok() != Some(Sha256::of(&raw)) {
            return Err(data_failure(None, "connected input pin"));
        }
        let manifest: Manifest = toml::from_str(
            std::str::from_utf8(&raw).map_err(|_| data_failure(None, "connected input text"))?,
        )
        .map_err(|_| data_failure(None, "connected input schema"))?;
        if manifest.format != "connected-ordinary-inputs-v1"
            || manifest.row != packet.row
            || manifest.initial_cut != packet.initial_cut
            || manifest.last_cut != packet.last_cut
        {
            return Err(data_failure(None, "connected reviewed scope"));
        }
        let mut files = source_files(&root, manifest.file)?;
        let steps = opportunities(manifest.opportunity, &files, content)?;
        if steps.keys().copied().collect::<Vec<_>>()
            != (manifest.initial_cut.saturating_add(1)..=manifest.last_cut).collect::<Vec<_>>()
        {
            return Err(data_failure(None, "connected complete interval"));
        }
        let records = (manifest.initial_cut..=manifest.last_cut)
            .map(|cut| {
                let name = format!("record-{cut:02}.bin");
                let bytes = files
                    .remove(&name)
                    .ok_or_else(|| data_failure(None, "connected aligned record"))?;
                Ok((cut, bytes))
            })
            .collect::<Result<BTreeMap<_, _>, Outcome>>()?;
        Ok(Self { steps, records })
    }

    pub fn current(&self, cut: u64) -> Result<&FrameInputs, Outcome> {
        self.steps
            .get(&cut)
            .ok_or_else(|| data_failure(Some(cut), "connected ordinary opportunity"))
    }

    pub fn aligned(&self, cut: u64, record: &oracle_record::FrameRecord) -> Result<(), Outcome> {
        let bytes = self
            .records
            .get(&cut)
            .ok_or_else(|| data_failure(Some(cut), "connected aligned source"))?;
        let original = oracle_record::lsnes::read(bytes)
            .map_err(|_| data_failure(Some(cut), "connected original record"))?;
        if original.wram != record.wram
            || original.cpu != record.cpu
            || original.cut != record.cut
            || original.video_frame != record.video_frame
            || original.pad != record.pad
            || original.joypad_reads != record.joypad_reads
            || original.wait_entry != record.wait_entry
            || original.overscan != record.overscan
        {
            return Err(data_failure(Some(cut), "connected cache/source alignment"));
        }
        Ok(())
    }
}

fn source_files(root: &Path, members: Vec<File>) -> Result<BTreeMap<String, Vec<u8>>, Outcome> {
    let mut files = BTreeMap::new();
    for member in members {
        if Path::new(&member.path)
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        {
            return Err(data_failure(None, "connected member path"));
        }
        let bytes = std::fs::read(root.join(&member.path))
            .map_err(|_| data_failure(None, "connected current source"))?;
        if Sha256::of(&bytes)
            != Sha256::try_from(member.sha256.as_str())
                .map_err(|_| data_failure(None, "connected member pin"))?
            || files.insert(member.path, bytes).is_some()
        {
            return Err(data_failure(None, "connected member pin"));
        }
    }
    Ok(files)
}

fn opportunities(
    records: Vec<Opportunity>,
    files: &BTreeMap<String, Vec<u8>>,
    content: &Content,
) -> Result<BTreeMap<u64, FrameInputs>, Outcome> {
    let mut steps = BTreeMap::new();
    for op in records {
        let inputs = step(&op, files, content)?;
        if steps.insert(op.cut, inputs).is_some() {
            return Err(data_failure(None, "connected unique opportunity"));
        }
    }
    Ok(steps)
}

#[derive(Debug, Deserialize, serde::Serialize)]
enum Chosen {
    Spin,
    Other,
}

#[derive(Debug, Deserialize, serde::Serialize)]
pub(crate) struct Choices {
    latest: Chosen,
    before: Chosen,
}

impl From<player::movement::Choices> for Choices {
    fn from(choices: player::movement::Choices) -> Self {
        Self {
            latest: classify(Some(choices.latest)),
            before: classify(choices.before),
        }
    }
}

const fn classify(pose: Option<player::pose::Pose>) -> Chosen {
    let Some(pose) = pose else {
        return Chosen::Other;
    };
    if pose.action.spins() {
        Chosen::Spin
    } else {
        Chosen::Other
    }
}

#[derive(Deserialize, serde::Serialize)]
struct OrdinaryMovement {
    position: types::Position,
    run: player::movement::Run,
    vertical: player::movement::Vertical,
    pose: player::pose::Pose,
    choices: Choices,
    seat: player::movement::Seat,
    jump_held: player::movement::JumpHeld,
    knockback: player::movement::Knockback,
}

pub(crate) fn state_observation(state: &player::movement::Samus) -> Observation {
    let bytes = if state.getaway == player::movement::Getaway::Idle
        && state.getaway_release_speed.is_none()
    {
        framed(&OrdinaryMovement {
            position: state.position,
            run: state.run,
            vertical: state.vertical,
            pose: state.pose,
            choices: state.choices.into(),
            seat: state.seat,
            jump_held: state.jump_held,
            knockback: state.knockback,
        })
    } else {
        framed(state)
    };
    Observation {
        field: "movement.state.complete".into(),
        bytes,
    }
}

pub(crate) fn playing_observation(figure: player::appearance::Figure) -> Observation {
    Observation {
        field: "appearance.playing".into(),
        bytes: framed(&figure),
    }
}

pub(crate) fn expected(
    bytes: &[u8],
    content: &appearance::Content,
) -> Result<Vec<Observation>, Outcome> {
    let mut fields = Vec::from([state_observation(&movement::seed(bytes)?)]);
    fields.extend(movement::expected(bytes, &movement::POSITION)?);
    let (state, playing) = appearance::running_animation(bytes, content)?;
    fields.extend(appearance::initial(state, content));
    fields.push(playing_observation(playing));
    fields.extend(camera::expected(bytes)?);
    fields.extend(movement::expected(bytes, &movement::TRAVELS)?);
    Ok(fields)
}

pub(crate) fn actual(
    state: &game::State,
    content: &appearance::Content,
    movement: Option<&player::movement::Outcome>,
) -> Result<Vec<Observation>, Outcome> {
    let (Some(samus), Some(appearance), Some(playing), Some(camera)) = (
        &state.movement,
        &state.appearance,
        state.playing,
        &state.camera,
    ) else {
        return Err(data_failure(None, "connected production owners"));
    };
    Ok(played_observations(
        samus, appearance, playing, camera, content, movement,
    ))
}

pub(crate) fn played_observations(
    samus: &player::movement::Samus,
    appearance: &player::appearance::AppearanceState,
    playing: player::appearance::Figure,
    camera: &::camera::Camera,
    content: &appearance::Content,
    movement: Option<&player::movement::Outcome>,
) -> Vec<Observation> {
    let mut fields = Vec::from([
        state_observation(samus),
        Observation::quantity("movement.position.x", i64::from(samus.position.x.0)),
        Observation::quantity("movement.position.y", i64::from(samus.position.y.0)),
    ]);
    fields.extend(appearance::actual(appearance, content));
    fields.push(playing_observation(playing));
    fields.extend(camera::initial(camera));
    fields.extend(
        [
            player::movement::Direction::Left,
            player::movement::Direction::Right,
            player::movement::Direction::Up,
            player::movement::Direction::Down,
        ]
        .map(|direction| {
            Observation::quantity(
                movement::travel_field(direction),
                travelled(movement, direction),
            )
        }),
    );
    fields
}

fn travelled(
    outcome: Option<&player::movement::Outcome>,
    direction: player::movement::Direction,
) -> i64 {
    let Some(outcome) = outcome else {
        return 0;
    };
    i64::from(outcome.travelled[direction].0.0)
}

#[cfg(test)]
mod tests;
