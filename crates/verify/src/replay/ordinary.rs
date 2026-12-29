use super::compare::Observation;
use super::{appearance, camera, data_failure, movement, read_le_word, result::Outcome};
use game::production::played::{CameraFrame, Inputs};
use serde::Deserialize;
use std::num::Wrapping;

pub(crate) struct Content {
    pub movement: game::production::MovementContent,
    pub appearance: appearance::Content,
    pub assets: data::assets::Content,
    pub rom: import::rom::Rom,
}

impl Content {
    pub(crate) fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        Self::with_intro(path).map(|loaded| loaded.content)
    }

    pub(crate) fn with_intro(path: &std::path::Path) -> Result<WithIntro, Outcome> {
        let rom = super::cartridge::open(path)?;
        let super::cartridge::ContentWithPlaces { assets, places } =
            super::cartridge::with_places(&rom)?;
        Ok(WithIntro {
            content: Self {
                movement: game::production::MovementContent::from_cartridge(&assets)
                    .map_err(|_| data_failure(None, "movement content relation"))?,
                appearance: appearance::Content::from_import(
                    &assets,
                    places.samus_clips,
                    places.samus_poses,
                ),
                assets,
                rom,
            },
            intro: places.intro,
        })
    }
}

pub(crate) struct WithIntro {
    pub content: Content,
    pub intro: import::intro::Places,
}

fn word(bytes: &[u8], at: usize) -> Result<u16, Outcome> {
    read_le_word(bytes, at).ok_or_else(|| data_failure(None, "ordinary current word"))
}

pub(crate) fn camera_room(bytes: &[u8]) -> Result<::camera::Room, Outcome> {
    let size = types::Pair {
        x: usize::from(word(bytes, 0x07a9)?),
        y: usize::from(word(bytes, 0x07ab)?),
    };
    let heights = ::camera::Heights {
        while_not_rising: core::num::Wrapping(word(bytes, 0x07ad)?),
        while_rising: core::num::Wrapping(word(bytes, 0x07af)?),
    };
    ::camera::Room::new(tilemap::SCREEN_COUNT, size, heights)
        .map_err(|_| data_failure(None, "played camera room"))
}

fn lead(bytes: &[u8]) -> Result<::camera::LeadSetting, Outcome> {
    match word(bytes, 0x0941)? {
        0 => Ok(::camera::LeadSetting::Ahead),
        2 => Ok(::camera::LeadSetting::Near),
        4 => Ok(::camera::LeadSetting::KeepLeft),
        6 => Ok(::camera::LeadSetting::KeepRight),
        _ => Err(data_failure(None, "ordinary camera lead")),
    }
}

pub(crate) fn camera_frame(before: &[u8], after: &[u8]) -> Result<CameraFrame, Outcome> {
    let changed = word(before, 0x0941)? != word(after, 0x0941)?;
    let lead_set = if changed { Some(lead(after)?) } else { None };
    Ok(CameraFrame {
        time: camera::time(after)?,
        lead_set,
    })
}

fn validate_seed_preconditions(
    controller: &[u8],
    animation: &[u8],
    late: &[u8],
) -> Result<(), Outcome> {
    for source in [controller, animation, late] {
        run_binding(source)?;
    }
    for source in [animation, late] {
        dry_liquid(source)?;
    }
    Ok(())
}

fn run_binding(source: &[u8]) -> Result<(), Outcome> {
    if word(source, 0x09b6)? == 0x8000 {
        Ok(())
    } else {
        Err(data_failure(None, "ordinary current run binding"))
    }
}

fn dry_liquid(source: &[u8]) -> Result<(), Outcome> {
    if word(source, 0x0a66)? != 0
        || word(source, 0x0a9c)? != 0
        || word(source, 0x195e)? & 0x8000 == 0
        || word(source, 0x1962)? & 0x8000 == 0
    {
        Err(data_failure(None, "ordinary current dry liquid"))
    } else {
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct HeldTurn {
    pub items: types::Set<types::Item>,
    pub activities: types::Set<player::appearance::Activity>,
    pub charge: player::appearance::Charge,
}

impl HeldTurn {
    pub(crate) fn seed(seed: &[u8], items: types::Set<types::Item>) -> Result<Self, Outcome> {
        validate_seed_preconditions(seed, seed, seed)?;
        Ok(Self {
            items,
            activities: appearance::activities(seed)?,
            charge: appearance::charge(seed)?,
        })
    }

    pub(crate) fn at_seed(&self, seed: &[u8]) -> Result<Inputs, Outcome> {
        Ok(self.for_turn(
            appearance::suit_and_grapple(seed)?,
            camera_frame(seed, seed)?,
        ))
    }

    pub(super) fn for_turn(
        &self,
        appearance::PoseInputs { suit, grapple }: appearance::PoseInputs,
        camera_frame: CameraFrame,
    ) -> Inputs {
        Inputs {
            held: types::Buttons::default(),
            pressed: types::Buttons::default(),
            items: self.items.into(),
            parity: types::Parity::Even,
            liquid: player::appearance::Liquid::NONE,
            activities: self.activities,
            charge: self.charge,
            suit,
            grapple,
            camera_frame,
        }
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

impl Choices {
    pub(crate) const fn observed(choices: player::movement::Choices) -> Self {
        Self {
            latest: classify(Some(choices.latest)),
            before: classify(choices.before),
        }
    }
}

const fn classify(pose: Option<player::pose::Pose>) -> Chosen {
    let Some(selected) = pose else {
        return Chosen::Other;
    };
    if selected.action.is_spin() {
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
                choices: Choices::observed(state.choices),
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
    let seed = state_observation(COMPLETE_MOVEMENT, &movement::seed(bytes)?)?;
    let position = movement::expected(bytes, &movement::POSITION)?;
    let drawn = appearance::running_animation(bytes, content)?;
    let initial = appearance::initial(drawn.animation, content)?;
    let playing = playing_observation(drawn.figure)?;
    let camera = camera::expected(bytes)?;
    let travels = movement::expected(bytes, &movement::TRAVELS)?;
    Ok(std::iter::once(seed)
        .chain(position)
        .chain(initial)
        .chain([playing])
        .chain(camera)
        .chain(travels)
        .collect())
}

pub(crate) fn played_observations(
    state: &game::production::played::State,
    content: &appearance::Content,
    movement: Option<&player::movement::Outcome>,
) -> Result<Vec<Observation>, Outcome> {
    let samus = &state.samus.movement;
    let types::Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    } = samus.position;
    let carried = [
        state_observation(COMPLETE_MOVEMENT, samus)?,
        Observation::quantity("movement.position.x", i64::from(x)),
        Observation::quantity("movement.position.y", i64::from(y)),
    ];
    let appearance = appearance::actual(&state.samus.appearance, content)?;
    let playing = playing_observation(state.samus.figure)?;
    let travels = [
        player::movement::Direction::Left,
        player::movement::Direction::Right,
        player::movement::Direction::Up,
        player::movement::Direction::Down,
    ]
    .map(|direction| travel_observation(movement, direction));
    Ok(carried
        .into_iter()
        .chain(appearance)
        .chain([playing])
        .chain(camera::initial(&state.camera))
        .chain(travels)
        .collect())
}

fn travel_observation(
    outcome: Option<&player::movement::Outcome>,
    direction: player::movement::Direction,
) -> Observation {
    Observation::quantity(
        movement::travel_field(direction),
        travelled(outcome, direction),
    )
}

fn travelled(
    outcome: Option<&player::movement::Outcome>,
    direction: player::movement::Direction,
) -> i64 {
    let Some(observed) = outcome else {
        return 0;
    };
    let player::movement::TravelDistance(Wrapping(distance)) = observed.travelled[direction];
    i64::from(distance)
}
