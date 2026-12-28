use super::{compare::Observation, data_failure, result::Outcome};
use collision::{ActorUpdates, ContactTime, Interactions};
use data::assets;
use game::production::weapons::ActorSlotIdentity;
use game::production::weapons::{ActorOccurrence, DoorOpportunity, QuietBeamWorld, WeaponsOutputs};
use game::weapons_projectiles_bridge::PowerContent;

use std::num::Wrapping;
use types::weapons::FiringDirection;

const HEADINGS: [FiringDirection; 10] = [
    FiringDirection::UpFacingRight,
    FiringDirection::UpRight,
    FiringDirection::Right,
    FiringDirection::DownRight,
    FiringDirection::DownFacingRight,
    FiringDirection::DownFacingLeft,
    FiringDirection::DownLeft,
    FiringDirection::Left,
    FiringDirection::UpLeft,
    FiringDirection::UpFacingLeft,
];

pub(crate) fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    let bytes = wram
        .get(at..at.saturating_add(2))
        .ok_or_else(|| data_failure(None, "weapons record word"))?;
    Ok(u16::from_le_bytes(
        bytes
            .try_into()
            .map_err(|_| data_failure(None, "weapons record word"))?,
    ))
}

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

pub(crate) fn heading(code: u16) -> Result<FiringDirection, Outcome> {
    HEADINGS
        .get(usize::from(code))
        .copied()
        .ok_or_else(|| data_failure(None, "weapons heading observation"))
}

pub(crate) struct Content {
    pub weapons: PowerContent,
    places: import::projectile::Places,
    door_radius: types::Radius,
}

impl Content {
    pub(crate) fn picture(&self, pointer: u16) -> Result<projectiles::PictureId, Outcome> {
        self.places
            .pictures
            .iter()
            .position(|at| *at == pointer)
            .and_then(|at| u16::try_from(at).ok())
            .map(projectiles::PictureId)
            .ok_or_else(|| data_failure(None, "weapons picture observation"))
    }

    pub(crate) fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        let rom = super::cartridge::open(path)?;
        let super::cartridge::ContentWithPlaces { assets, places } =
            super::cartridge::with_places(&rom)?;
        let weapons = PowerContent::new(assets.projectiles)
            .map_err(|_| data_failure(None, "projectile content relation"))?;
        Ok(Self {
            weapons,
            places: places.projectile,
            door_radius: assets.rooms.actors.ceres_door_radius,
        })
    }
}

pub(crate) fn seed(wram: &[u8], content: &Content) -> Result<projectiles::State, Outcome> {
    let state = decode(wram, content)?;
    if state.slots.values().any(|shot| shot.body().is_some()) {
        return Err(unsupported(
            "weapons occupied start needs independent retained appearance",
        ));
    }
    content
        .weapons
        .validate_state(&state)
        .map_err(|_| data_failure(None, "weapons initial state relation"))?;
    Ok(state)
}

pub(crate) struct Input {
    pub update: projectiles::UpdateInput,
    pub world: QuietBeamWorld,
    pub opportunities: Vec<DoorOpportunity>,
}

pub(crate) fn ordinary_input(
    wram: &[u8],
    content: &Content,
    slots: impl Iterator<Item = u8>,
) -> Result<Input, Outcome> {
    if word(wram, 0x0998)? != 8
        || word(wram, 0x09a6)? != 0
        || word(wram, 0x0a42)? != 0xe695
        || word(wram, 0x0d32)? != 0xc4f0
        || word(wram, 0x0a76)? != 0
        || word(wram, 0x09d2)? != 0
    {
        return Err(unsupported("watched ordinary weapons caller inputs"));
    }
    let pose = data::pose::PoseId(word(wram, 0x0a1c)?);
    let previous_pose = data::pose::PoseId(word(wram, 0x0a24)?);
    let binding = word(wram, 0x09b2)?;
    let movement = word(wram, 0x0a1f)?.to_le_bytes()[0];
    if !matches!(movement, 0 | 1 | 2 | 5 | 6 | 16 | 21) {
        return Err(unsupported("independently admitted cannon eligibility"));
    }
    let pending = word(wram, 0x0b5e)?;
    let distance = |at| -> Result<projectiles::MovementDistance, Outcome> {
        Ok(projectiles::MovementDistance {
            whole: word(wram, at)?,
            fraction: projectiles::PixelFraction(word(wram, at.saturating_add(2))?),
        })
    };
    let update = projectiles::UpdateInput {
        mode: types::weapons::UpdateMode::CannonAndShots,
        clock: match word(wram, 0x0a78)? {
            0 => projectiles::CannonClock::Running,
            _ => projectiles::CannonClock::Stopped,
        },
        cannon: projectiles::CannonInput {
            shoot: if word(wram, 0x008b)? & binding != 0 {
                projectiles::ShootButton::Held
            } else {
                projectiles::ShootButton::Up
            },
            new_press: if word(wram, 0x008f)? & binding != 0 {
                projectiles::ShootPress::New
            } else {
                projectiles::ShootPress::None
            },
            previous_new_press: if word(wram, 0x0e00)? & binding != 0 {
                projectiles::ShootPress::New
            } else {
                projectiles::ShootPress::None
            },
            muzzle: content
                .weapons
                .muzzle(pose)
                .map_err(|_| data_failure(None, "current muzzle content"))?,
            previous_muzzle: content
                .weapons
                .muzzle(previous_pose)
                .map_err(|_| data_failure(None, "previous muzzle content"))?
                .aim,
            muzzle_motion: match movement {
                1 => projectiles::MuzzleMotion::Moving,
                _ => projectiles::MuzzleMotion::Stationary,
            },
            pending_aim: if pending == 0 {
                None
            } else {
                Some(heading(pending & 255)?)
            },
            centre: projectiles::SamusCentre(types::Pair {
                x: word(wram, 0x0af6)?,
                y: word(wram, 0x0afa)?,
            }),
        },
        inheritance: projectiles::Inheritance {
            left: distance(0x0daa)?,
            right: distance(0x0dae)?,
            up: distance(0x0db2)?,
            down: distance(0x0db6)?,
            camera_vertical_fraction: projectiles::PixelFraction(word(wram, 0x0da8)?),
        },
        camera: projectiles::ScreenOrigin(types::Pair {
            x: word(wram, 0x0911)?,
            y: word(wram, 0x0915)?,
        }),
        room: projectiles::RoomScreens(types::Pair {
            x: word(wram, 0x07a9)?,
            y: word(wram, 0x07ab)?,
        }),
    };
    let world = terrain(wram)?;
    let opportunities = slots
        .enumerate()
        .map(|(occurrence, slot)| {
            opportunity(wram, occurrence, usize::from(slot), content.door_radius)
        })
        .collect::<Result<Vec<DoorOpportunity>, Outcome>>()?;
    Ok(Input {
        update,
        world,
        opportunities,
    })
}

pub(crate) fn terrain(wram: &[u8]) -> Result<QuietBeamWorld, Outcome> {
    let width = word(wram, 0x07a5)?;
    let height = word(wram, 0x07a7)?;
    let count = usize::from(width)
        .checked_mul(usize::from(height))
        .ok_or_else(|| data_failure(None, "weapons terrain size"))?;
    let words = crate::source::LEVEL_DATA
        .read(wram)
        .map_err(|_| data_failure(None, "weapons terrain words"))?;
    let bts = crate::source::BTS
        .read(wram)
        .map_err(|_| data_failure(None, "weapons terrain BTS"))?;
    let level_words = words
        .get(
            ..count
                .checked_mul(2)
                .ok_or_else(|| data_failure(None, "weapons terrain size"))?,
        )
        .ok_or_else(|| data_failure(None, "weapons terrain words"))?;
    let block_types = bts
        .get(..count)
        .ok_or_else(|| data_failure(None, "weapons terrain BTS"))?;
    let (chunks, _) = level_words.as_chunks::<2>();
    let cells = chunks
        .iter()
        .zip(block_types)
        .map(|(bytes, block_type)| {
            data::level::Block::new(u16::from_le_bytes(*bytes), *block_type).kind
        })
        .collect::<Vec<data::level::BlockKind>>();
    QuietBeamWorld::new(width, height, &cells)
        .map_err(|_| unsupported("weapons terrain production capability"))
}

fn opportunity(
    wram: &[u8],
    occurrence: usize,
    slot: usize,
    radius: types::Radius,
) -> Result<DoorOpportunity, Outcome> {
    let offset = slot.saturating_mul(64);
    let w = |at: usize| word(wram, at.saturating_add(offset));
    if w(0x0f78)? != 0xe23f || !matches!(w(0x0fb4)?, 0 | 1 | 4) || w(0x0f88)? & 4 != 0 {
        return Err(unsupported("watched single-box Ceres door actor"));
    }
    let door = if w(0x0f86)? & 0x0400 != 0 {
        collision::DoorContact::Passable
    } else if matches!(w(0x0f8e)?, 0 | 0x804d) {
        collision::DoorContact::WithoutFigure
    } else {
        if radius.x != Wrapping(w(0x0f82)?) || radius.y != Wrapping(w(0x0f84)?) {
            return Err(unsupported("Ceres door box differs from its species"));
        }
        collision::DoorContact::Box(types::Hitbox {
            centre: types::Pair {
                x: Wrapping(w(0x0f7a)?),
                y: Wrapping(w(0x0f7e)?),
            },
            radius,
        })
    };
    Ok(DoorOpportunity {
        occurrence: ActorOccurrence(occurrence),
        actor: ActorSlotIdentity(u8::try_from(slot).map_err(|_| data_failure(None, "actor slot"))?),
        door,
        conditions: collision::ContactConditions {
            actor_updates: match word(wram, 0x0e4c)? {
                0 => ActorUpdates::Disabled,
                _ => ActorUpdates::Enabled,
            },
            interactions: match word(wram, 0x0e12)? {
                0 => Interactions::Enabled,
                _ => Interactions::Disabled,
            },
            samus_time: match word(wram, 0x0a78)? {
                0 => ContactTime::Running,
                _ => ContactTime::Stopped,
            },
            enemies_time: match word(wram, 0x185e)? {
                0 => ContactTime::Running,
                _ => ContactTime::Stopped,
            },
            processing_membership: collision::ProcessingMembership::Present,
            protection_remaining: collision::ProtectionFrames(w(0x0fa0)?),
        },
    })
}

fn decode(wram: &[u8], content: &Content) -> Result<projectiles::State, Outcome> {
    let initial_state = projectiles::State::newly_created();
    let mut state = projectiles::State {
        cooldown: projectiles::ShotCooldown(word(wram, 0x0ccc)?),
        count: projectiles::ShotCount(word(wram, 0x0cce)?),
        ..initial_state
    };
    for (index, shot) in state.slots.values_mut().enumerate() {
        *shot = observed_slot(wram, index.saturating_mul(2), content)?;
    }
    if state.count.is_empty()
        && state
            .slots
            .values()
            .any(|shot| matches!(shot, projectiles::ShotState::Flying { .. }))
    {
        Err(unsupported("zero-count flying observation"))
    } else {
        Ok(state)
    }
}

fn observed_slot(
    wram: &[u8],
    offset: usize,
    content: &Content,
) -> Result<projectiles::ShotState, Outcome> {
    let w = |at: usize| word(wram, at.saturating_add(offset));
    let trail = projectiles::WrappingTimer(w(0x0c90)?);
    let fraction = types::Pair {
        x: projectiles::PixelFraction(w(0x0b8c)?),
        y: projectiles::PixelFraction(w(0x0ba0)?),
    };
    let pointer = w(0x0c40)?;
    if pointer == 0 {
        return Ok(projectiles::ShotState::Free {
            trail,
            retained_fraction: fraction,
        });
    }
    let direction = w(0x0c04)?;
    if direction & !0x001f != 0 {
        return Err(data_failure(None, "weapons direction flags"));
    }
    let heading = heading(direction & 15)?;
    let id = match w(0x0c18)? {
        0x8000 => Ok(assets::projectile::ClipId::Flight(heading)),
        0x8700 => Ok(assets::projectile::ClipId::Impact),
        _ => Err(unsupported("weapons phase observation")),
    }?;
    let places = content
        .places
        .clips
        .iter()
        .find(|places| places.id == id)
        .ok_or_else(|| data_failure(None, "weapons clip observation"))?;
    let cursor = match places.frames.iter().position(|at| *at == pointer) {
        Some(at) => Ok(at),
        None if pointer == places.end => Ok(places.frames.len()),
        None => Err(data_failure(None, "weapons cursor observation")),
    }?;
    let body = projectiles::ShotBody {
        kind: projectiles::ShotKind::Beam,
        position: types::Pair {
            x: projectiles::FixedPosition::from_parts(w(0x0b64)?, fraction.x),
            y: projectiles::FixedPosition::from_parts(w(0x0b78)?, fraction.y),
        },
        heading,
        speed: types::Pair {
            x: projectiles::BeamSpeed(w(0x0bdc)?.cast_signed()),
            y: projectiles::BeamSpeed(w(0x0bf0)?.cast_signed()),
        },
        radius: types::Pair {
            x: projectiles::Radius(
                u8::try_from(w(0x0bb4)?).map_err(|_| data_failure(None, "weapons radius"))?,
            ),
            y: projectiles::Radius(
                u8::try_from(w(0x0bc8)?).map_err(|_| data_failure(None, "weapons radius"))?,
            ),
        },
        damage: projectiles::Damage::new(w(0x0c2c)?)
            .ok_or_else(|| data_failure(None, "weapons damage"))?,
        trail,
        clip: projectiles::ClipId::PowerBeam(id),
        next_frame: projectiles::ClipFrame::new(cursor, places.frames.len())
            .ok_or_else(|| data_failure(None, "weapons cursor relation"))?,
        remaining_hold: projectiles::WrappingTimer(w(0x0c54)?),
        picture: Some(content.picture(w(0x0cb8)?)?),
        trail_appearance: None,
    };
    Ok(match id {
        assets::projectile::ClipId::Flight(_) => projectiles::ShotState::Flying {
            body,
            consumed: if direction & 16 != 0 {
                projectiles::ShotConsumption::Consumed
            } else {
                projectiles::ShotConsumption::Available
            },
        },
        assets::projectile::ClipId::Impact => {
            if direction & 16 != 0 {
                return Err(unsupported(
                    "occupied impact has unrepresented consumed marker",
                ));
            }
            projectiles::ShotState::Impact { body }
        }
    })
}

pub(crate) fn expected(wram: &[u8], content: &Content) -> Result<Vec<Observation>, Outcome> {
    project(&decode(wram, content)?)
}

pub(crate) fn actual(
    state: &projectiles::State,
    _outputs: &WeaponsOutputs,
) -> Result<Vec<Observation>, Outcome> {
    project(state)
}
pub(crate) fn initial(state: &projectiles::State) -> Result<Vec<Observation>, Outcome> {
    project(state)
}

#[derive(serde::Serialize)]
struct RecordedBeam {
    position: types::Pair<projectiles::FixedPosition>,
    heading: FiringDirection,
    speed: types::Pair<projectiles::BeamSpeed>,
    radius: types::Pair<projectiles::Radius>,
    damage: projectiles::Damage,
    trail: projectiles::WrappingTimer,
    clip: &'static str,
    next_frame: projectiles::ClipFrame,
    remaining_hold: projectiles::WrappingTimer,
    picture: Option<String>,
}

impl RecordedBeam {
    fn observed(body: &projectiles::ShotBody) -> Self {
        Self {
            position: body.position,
            heading: body.heading,
            speed: body.speed,
            radius: body.radius,
            damage: body.damage,
            trail: body.trail,
            clip: game::exact::projectiles::archived_clip_name(body.clip),
            next_frame: body.next_frame,
            remaining_hold: body.remaining_hold,
            picture: body
                .picture
                .map(game::exact::projectiles::archived_picture_name),
        }
    }
}

#[derive(serde::Serialize)]
enum Slot {
    Free {
        trail: projectiles::WrappingTimer,
        retained_fraction: types::Pair<projectiles::PixelFraction>,
    },
    Flying(RecordedBeam),
    Impact(RecordedBeam),
}

fn project(state: &projectiles::State) -> Result<Vec<Observation>, Outcome> {
    let (slots, markers): (Vec<_>, Vec<_>) = state
        .slots
        .values()
        .map(|shot| {
            let available = projectiles::ShotConsumption::Available;
            match shot {
                projectiles::ShotState::Free {
                    trail,
                    retained_fraction,
                } => (
                    Slot::Free {
                        trail: *trail,
                        retained_fraction: *retained_fraction,
                    },
                    available,
                ),
                projectiles::ShotState::Flying { body, consumed } => {
                    (Slot::Flying(RecordedBeam::observed(body)), *consumed)
                }
                projectiles::ShotState::Impact { body } => {
                    (Slot::Impact(RecordedBeam::observed(body)), available)
                }
            }
        })
        .unzip();
    Ok(Vec::from([
        Observation::encoded("weapons.state", &(state.cooldown, state.count, slots))?,
        Observation::encoded("contact.consumed-markers", &markers)?,
    ]))
}
