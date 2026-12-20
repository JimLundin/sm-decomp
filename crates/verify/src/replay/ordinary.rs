use super::compare::Observation;
use super::{appearance, camera, data_failure, movement, result::Outcome};
use game::production::played::{CameraFrame, Inputs};
use serde::Deserialize;

pub(crate) struct Content {
    pub movement: game::production::MovementContent,
    pub appearance: appearance::Content,
    pub samus_sources: std::sync::Arc<[data::dma::GraphicsRef]>,
    pub standing_sources: data::dma::StandingStripSources,
    pub assets: data::assets::Content,
    pub rom: import::rom::Rom,
}

impl Content {
    pub(crate) fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        let rom = super::cartridge::open(path)?;
        let (assets, places) = super::cartridge::with_places(&rom)?;
        Ok(Self {
            movement: movement::from_poses(&places.samus_poses)?,
            appearance: appearance::Content::from_import(
                &assets,
                places.samus_clips,
                places.samus_poses,
            ),
            samus_sources: places.samus_sources,
            standing_sources: places.samus_standing_sources,
            assets,
            rom,
        })
    }
}

fn word(bytes: &[u8], at: usize) -> Result<u16, Outcome> {
    let raw = bytes
        .get(at..at.saturating_add(2))
        .ok_or_else(|| data_failure(None, "ordinary current word"))?;
    Ok(u16::from_le_bytes(raw.try_into().map_err(|_| {
        data_failure(None, "ordinary current word")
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

fn lead(bytes: &[u8]) -> Result<::camera::LeadSetting, Outcome> {
    Ok(match word(bytes, 0x0941)? {
        0 => ::camera::LeadSetting::Ahead,
        2 => ::camera::LeadSetting::Near,
        4 => ::camera::LeadSetting::KeepLeft,
        6 => ::camera::LeadSetting::KeepRight,
        _ => return Err(data_failure(None, "ordinary camera lead")),
    })
}

pub(crate) fn camera_frame(before: &[u8], after: &[u8]) -> Result<CameraFrame, Outcome> {
    let changed = word(before, 0x0941)? != word(after, 0x0941)?;
    let time_stopped = word(after, 0x0a78)? != 0;
    let lead_set = if changed { Some(lead(after)?) } else { None };
    Ok(CameraFrame {
        time: time_stopped.into(),
        lead_set,
    })
}

fn dry_and_bound(controller: &[u8], animation: &[u8], late: &[u8]) -> Result<(), Outcome> {
    for source in [controller, animation, late] {
        if word(source, 0x09b6)? != 0x8000 {
            return Err(data_failure(None, "ordinary current run binding"));
        }
    }
    for source in [animation, late] {
        if word(source, 0x0a66)? != 0
            || word(source, 0x0a9c)? != 0
            || word(source, 0x195e)? & 0x8000 == 0
            || word(source, 0x1962)? & 0x8000 == 0
        {
            return Err(data_failure(None, "ordinary current dry liquid"));
        }
    }
    Ok(())
}

pub(crate) fn seed_inputs(
    seed: &[u8],
    items: types::Set<types::Item>,
    geometry: game::production::world::MovementWorld,
) -> Result<Inputs, Outcome> {
    HeldTurn::seed(seed, items, geometry)?.at_seed(seed)
}

#[derive(Clone)]
pub(crate) struct HeldTurn {
    pub energy: types::WholeEnergy,
    pub items: types::Set<types::Item>,
    pub activities: types::Set<player::appearance::Activity>,
    pub geometry: game::production::world::MovementWorld,
    pub appearance: AppearanceInputs,
}

impl HeldTurn {
    pub(crate) fn seed(
        seed: &[u8],
        items: types::Set<types::Item>,
        geometry: game::production::world::MovementWorld,
    ) -> Result<Self, Outcome> {
        dry_and_bound(seed, seed, seed)?;
        Ok(Self {
            energy: appearance::energy(seed)?,
            items,
            activities: appearance::activities(seed)?,
            geometry,
            appearance: AppearanceInputs::seed(seed)?,
        })
    }

    pub(crate) fn at_seed(&self, seed: &[u8]) -> Result<Inputs, Outcome> {
        Ok(self.for_turn(
            appearance::suit_and_grapple(seed)?,
            camera_frame(seed, seed)?,
        ))
    }

    pub(crate) fn for_turn(
        &self,
        (suit, grapple): (types::suit::Suit, player::appearance::GrappleActivity),
        camera_frame: CameraFrame,
    ) -> Inputs {
        Inputs {
            held: types::Buttons::default(),
            pressed: types::Buttons::default(),
            items: self.items.into(),
            parity: types::Parity::Even,
            energy: self.energy,
            liquid: player::appearance::Liquid::NONE,
            sounds_waiting: self.appearance.waiting,
            activities: self.activities,
            charge: self.appearance.charge,
            suit,
            grapple,
            geometry: self.geometry.clone(),
            camera_frame,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AppearanceInputs {
    pub(crate) waiting: player::appearance::SoundsWaiting,
    pub(crate) charge: player::appearance::Charge,
}

impl AppearanceInputs {
    pub(crate) fn seed(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            waiting: appearance::sounds_waiting(wram)?,
            charge: appearance::charge(wram)?,
        })
    }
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

pub(crate) fn state_observation(
    field: &str,
    state: &player::movement::Samus,
) -> Result<Observation, Outcome> {
    if state.getaway == player::movement::Getaway::Idle && state.getaway_release_speed.is_none() {
        Observation::encoded(
            field,
            &OrdinaryMovement {
                position: state.position,
                run: state.run,
                vertical: state.vertical,
                pose: state.pose,
                choices: state.choices.into(),
                seat: state.seat,
                jump_held: state.jump_held,
                knockback: state.knockback,
            },
        )
    } else {
        Observation::encoded(field, state)
    }
}

const COMPLETE_MOVEMENT: &str = "movement.state.complete";

pub(crate) fn playing_observation(
    figure: player::appearance::Figure,
) -> Result<Observation, Outcome> {
    Observation::encoded("appearance.playing", &figure)
}

pub(crate) fn expected(
    bytes: &[u8],
    content: &appearance::Content,
) -> Result<Vec<Observation>, Outcome> {
    let mut fields = Vec::from([state_observation(
        COMPLETE_MOVEMENT,
        &movement::seed(bytes)?,
    )?]);
    fields.extend(movement::expected(bytes, &movement::POSITION)?);
    let (state, playing) = appearance::running_animation(bytes, content)?;
    fields.extend(appearance::initial(state, content));
    fields.push(playing_observation(playing)?);
    fields.extend(camera::expected(bytes)?);
    fields.extend(movement::expected(bytes, &movement::TRAVELS)?);
    Ok(fields)
}

pub(crate) fn played_observations(
    state: &game::production::played::State,
    content: &appearance::Content,
    movement: Option<&player::movement::Outcome>,
) -> Result<Vec<Observation>, Outcome> {
    let samus = &state.samus.movement;
    let mut fields = Vec::from([
        state_observation(COMPLETE_MOVEMENT, samus)?,
        Observation::quantity("movement.position.x", i64::from(samus.position.x.0)),
        Observation::quantity("movement.position.y", i64::from(samus.position.y.0)),
    ]);
    fields.extend(appearance::actual(&state.samus.appearance, content));
    fields.push(playing_observation(state.samus.figure)?);
    fields.extend(camera::initial(&state.camera));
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
    Ok(fields)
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
