use super::{compare::Observation, data_failure, result::Outcome};
use data::assets::projectile as asset;
use enum_map::EnumMap;
use game::production::weapons::ActorSlotIdentity;
use game::production::weapons::{ActorOccurrence, DoorOpportunity, QuietBeamWorld, WeaponsOutputs};
use game::weapons_projectiles_bridge::{self as bridge, PowerContent};
use projectiles as beam;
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

const fn heading_name(heading: FiringDirection) -> &'static str {
    match heading {
        FiringDirection::DownLeft => "DownLeft",
        FiringDirection::DownRight => "DownRight",
        FiringDirection::DownFacingLeft => "DownFacingLeft",
        FiringDirection::DownFacingRight => "DownFacingRight",
        FiringDirection::Left => "Left",
        FiringDirection::Right => "Right",
        FiringDirection::UpLeft => "UpLeft",
        FiringDirection::UpRight => "UpRight",
        FiringDirection::UpFacingLeft => "UpFacingLeft",
        FiringDirection::UpFacingRight => "UpFacingRight",
    }
}

pub(crate) fn heading(code: u16) -> Result<FiringDirection, Outcome> {
    HEADINGS
        .get(usize::from(code))
        .copied()
        .ok_or_else(|| data_failure(None, "weapons heading observation"))
}

pub struct Content {
    pub weapons: PowerContent,
    places: import::projectile::Places,
    door_radius: types::Radius,
}

impl Content {
    pub(crate) fn picture(&self, pointer: u16) -> Result<beam::PictureId, Outcome> {
        self.places
            .pictures
            .iter()
            .position(|at| *at == pointer)
            .and_then(|at| u16::try_from(at).ok())
            .map(bridge::picture)
            .ok_or_else(|| data_failure(None, "weapons picture observation"))
    }

    pub fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        let rom = super::cartridge::open(path)?;
        let (assets, places) = super::cartridge::with_places(&rom)?;
        let weapons = PowerContent::new(assets.projectiles)
            .map_err(|_| data_failure(None, "projectile content relation"))?;
        Ok(Self {
            weapons,
            places: places.projectile,
            door_radius: assets.rooms.actors.ceres_door_radius,
        })
    }
}

pub fn seed(wram: &[u8], content: &Content) -> Result<beam::State, Outcome> {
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

pub struct Input {
    pub update: beam::UpdateInput,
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
    let distance = |at| -> Result<beam::MovementDistance, Outcome> {
        Ok(beam::MovementDistance {
            whole: word(wram, at)?,
            fraction: beam::PixelFraction(word(wram, at.saturating_add(2))?),
        })
    };
    let update = beam::UpdateInput {
        mode: types::weapons::UpdateMode::CannonAndShots,
        clock: beam::CannonClock::from(word(wram, 0x0a78)? != 0),
        cannon: beam::CannonInput {
            shoot: beam::ShootButton::from(word(wram, 0x008b)? & binding != 0),
            new_press: beam::ShootPress::from(word(wram, 0x008f)? & binding != 0),
            previous_new_press: beam::ShootPress::from(word(wram, 0x0e00)? & binding != 0),
            muzzle: content
                .weapons
                .muzzle(pose)
                .map_err(|_| data_failure(None, "current muzzle content"))?,
            previous_muzzle: content
                .weapons
                .muzzle(previous_pose)
                .map_err(|_| data_failure(None, "previous muzzle content"))?
                .aim,
            muzzle_motion: beam::MuzzleMotion::from(movement == 1),
            pending_aim: if pending == 0 {
                None
            } else {
                Some(heading(pending & 255)?)
            },
            centre: beam::SamusCentre(types::Pair {
                x: word(wram, 0x0af6)?,
                y: word(wram, 0x0afa)?,
            }),
        },
        inheritance: beam::Inheritance {
            left: distance(0x0daa)?,
            right: distance(0x0dae)?,
            up: distance(0x0db2)?,
            down: distance(0x0db6)?,
            camera_vertical_fraction: beam::PixelFraction(word(wram, 0x0da8)?),
        },
        camera: beam::ScreenOrigin(types::Pair {
            x: word(wram, 0x0911)?,
            y: word(wram, 0x0915)?,
        }),
        room: beam::RoomScreens(types::Pair {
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
        .collect::<Result<Vec<_>, _>>()?;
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
    let words = words
        .get(
            ..count
                .checked_mul(2)
                .ok_or_else(|| data_failure(None, "weapons terrain size"))?,
        )
        .ok_or_else(|| data_failure(None, "weapons terrain words"))?;
    let bts = bts
        .get(..count)
        .ok_or_else(|| data_failure(None, "weapons terrain BTS"))?;
    let cells = words
        .as_chunks::<2>()
        .0
        .iter()
        .zip(bts)
        .map(|(bytes, bts)| data::level::Block::new(u16::from_le_bytes(*bytes), *bts).kind)
        .collect::<Vec<_>>();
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
        if radius.x.0 != w(0x0f82)? || radius.y.0 != w(0x0f84)? {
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
            actor_updates_enabled: word(wram, 0x0e4c)? != 0,
            interactions_enabled: word(wram, 0x0e12)? == 0,
            samus_time_stopped: word(wram, 0x0a78)? != 0,
            enemies_stopped_in_time: word(wram, 0x185e)? != 0,
            processing_membership: true,
            protection_remaining: collision::ProtectionFrames(w(0x0fa0)?),
        },
    })
}

fn decode(wram: &[u8], content: &Content) -> Result<beam::State, Outcome> {
    let mut state = beam::State::reset(EnumMap::from_fn(|_| types::Pair {
        x: beam::PixelFraction(0),
        y: beam::PixelFraction(0),
    }));
    state.cooldown = beam::FrameWord(word(wram, 0x0ccc)?);
    state.count = beam::ShotCount(word(wram, 0x0cce)?);
    for (index, shot) in state.slots.values_mut().enumerate() {
        *shot = observed_slot(wram, index.saturating_mul(2), content)?;
    }
    if state.count.0 == 0
        && state
            .slots
            .values()
            .any(|shot| matches!(shot, beam::ShotState::Flying { .. }))
    {
        return Err(unsupported("zero-count flying observation"));
    }
    Ok(state)
}

fn observed_slot(
    wram: &[u8],
    offset: usize,
    content: &Content,
) -> Result<beam::ShotState, Outcome> {
    let w = |at: usize| word(wram, at.saturating_add(offset));
    let trail = beam::FrameWord(w(0x0c90)?);
    let fraction = types::Pair {
        x: beam::PixelFraction(w(0x0b8c)?),
        y: beam::PixelFraction(w(0x0ba0)?),
    };
    let pointer = w(0x0c40)?;
    if pointer == 0 {
        return Ok(beam::ShotState::Free {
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
        0x8000 => asset::ClipId::Flight(heading),
        0x8700 => asset::ClipId::Impact,
        _ => return Err(unsupported("weapons phase observation")),
    };
    let places = content
        .places
        .clips
        .iter()
        .find(|places| places.id == id)
        .ok_or_else(|| data_failure(None, "weapons clip observation"))?;
    let cursor = match places.frames.iter().position(|at| *at == pointer) {
        Some(at) => at,
        None if pointer == places.end => places.frames.len(),
        None => return Err(data_failure(None, "weapons cursor observation")),
    };
    let body = beam::ShotBody {
        kind: beam::ShotKind::Beam,
        position: types::Pair {
            x: beam::FixedPosition::from_parts(w(0x0b64)?, fraction.x),
            y: beam::FixedPosition::from_parts(w(0x0b78)?, fraction.y),
        },
        heading,
        speed: types::Pair {
            x: beam::BeamSpeed(w(0x0bdc)?.cast_signed()),
            y: beam::BeamSpeed(w(0x0bf0)?.cast_signed()),
        },
        radius: types::Pair {
            x: beam::Radius(
                u8::try_from(w(0x0bb4)?).map_err(|_| data_failure(None, "weapons radius"))?,
            ),
            y: beam::Radius(
                u8::try_from(w(0x0bc8)?).map_err(|_| data_failure(None, "weapons radius"))?,
            ),
        },
        damage: beam::Damage::new(w(0x0c2c)?)
            .ok_or_else(|| data_failure(None, "weapons damage"))?,
        trail,
        clip: bridge::clip_id(id),
        next_frame: beam::ClipFrame::new(cursor, places.frames.len())
            .ok_or_else(|| data_failure(None, "weapons cursor relation"))?,
        remaining_hold: beam::FrameWord(w(0x0c54)?),
        picture: Some(content.picture(w(0x0cb8)?)?),
        trail_appearance: None,
    };
    Ok(match id {
        asset::ClipId::Flight(_) => beam::ShotState::Flying {
            body,
            consumed: beam::ShotConsumption::from(direction & 16 != 0),
        },
        asset::ClipId::Impact => {
            if direction & 16 != 0 {
                return Err(unsupported(
                    "occupied impact has unrepresented consumed marker",
                ));
            }
            beam::ShotState::Impact { body }
        }
    })
}

pub fn expected(wram: &[u8], content: &Content) -> Result<Vec<Observation>, Outcome> {
    Ok(project(&decode(wram, content)?))
}

pub fn actual(state: &beam::State, _outputs: &WeaponsOutputs) -> Vec<Observation> {
    project(state)
}
pub fn initial(state: &beam::State) -> Vec<Observation> {
    project(state)
}

fn project(state: &beam::State) -> Vec<Observation> {
    let mut bytes = Vec::new();
    bytes.extend(state.cooldown.0.to_le_bytes());
    bytes.extend(state.count.0.to_le_bytes());
    let mut markers = Vec::new();
    for shot in state.slots.values() {
        let (phase, marker) = match shot {
            beam::ShotState::Free { .. } => (0_u8, false),
            beam::ShotState::Flying { consumed, .. } => (1, bool::from(*consumed)),
            beam::ShotState::Impact { .. } => (2, false),
        };
        bytes.push(phase);
        markers.push(u8::from(marker));
        match shot {
            beam::ShotState::Free {
                trail,
                retained_fraction,
            } => {
                bytes.extend(trail.0.to_le_bytes());
                bytes.extend(retained_fraction.x.0.to_le_bytes());
                bytes.extend(retained_fraction.y.0.to_le_bytes());
            }
            beam::ShotState::Flying { body, .. } | beam::ShotState::Impact { body } => {
                bytes.extend(body.position.x.0.to_le_bytes());
                bytes.extend(body.position.y.0.to_le_bytes());
                bytes.extend(body.speed.x.0.to_le_bytes());
                bytes.extend(body.speed.y.0.to_le_bytes());
                bytes.extend([body.radius.x.0, body.radius.y.0]);
                bytes.extend(body.damage.get().to_le_bytes());
                bytes.extend(body.trail.0.to_le_bytes());
                bytes.extend(body.remaining_hold.0.to_le_bytes());
                bytes.extend(body.next_frame.index().to_string().as_bytes());
                bytes.push(0);
                bytes.extend(heading_name(body.heading).as_bytes());
                bytes.push(0);
                bytes.extend(body.clip.0.as_bytes());
                bytes.push(0);
                bytes.extend(body.picture.iter().flat_map(|picture| picture.0.bytes()));
                bytes.push(0);
            }
        }
    }
    Vec::from([
        Observation {
            field: "weapons.state".to_owned(),
            bytes,
        },
        Observation {
            field: "contact.consumed-markers".to_owned(),
            bytes: markers,
        },
    ])
}
