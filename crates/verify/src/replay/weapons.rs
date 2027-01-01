pub(super) mod launch;

use super::{compare::Observation, data_failure, result::Outcome};
use collision::{ActorUpdates, ContactTime, Interactions};
use data::assets;
use enum_map::Enum;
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
            .position(|&at| at == pointer)
            .and_then(|at| u16::try_from(at).ok())
            .map(projectiles::PictureId)
            .ok_or_else(|| data_failure(None, "weapons picture observation"))
    }

    pub(crate) fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        let rom = super::cartridge::open(path)?;
        Self::from_import(super::cartridge::with_places(&rom)?)
    }

    fn from_import(
        super::cartridge::ContentWithPlaces { assets, places }: super::cartridge::ContentWithPlaces,
    ) -> Result<Self, Outcome> {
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
        Err(unsupported(
            "weapons occupied start needs independent retained appearance",
        ))
    } else {
        content
            .weapons
            .validate_state(&state)
            .map_err(|_| data_failure(None, "weapons initial state relation"))?;
        Ok(state)
    }
}

pub(crate) struct Input {
    pub update: projectiles::UpdateInput,
    pub world: QuietBeamWorld,
    pub opportunities: Vec<DoorOpportunity>,
}

pub(crate) fn ordinary_input(
    wram: &[u8],
    content: &Content,
    slots: &[u8],
) -> Result<Input, Outcome> {
    watched_callers(wram)?;
    let words = CannonWords::read(wram)?;
    let update = update_input(wram, content, &words)?;
    let world = terrain(wram)?;
    let opportunities = slots
        .iter()
        .copied()
        .enumerate()
        .map(|(occurrence, slot)| opportunity(wram, occurrence, slot, content.door_radius))
        .collect::<Result<Vec<DoorOpportunity>, Outcome>>()?;
    Ok(Input {
        update,
        world,
        opportunities,
    })
}

#[cfg(test)]
pub(crate) fn power_input(
    origin: &oracle_record::FrameRecord,
) -> Result<game::production::contacts::Power, Outcome> {
    use projectiles::PowerPose;
    let wram = &origin.wram;
    watched_callers(wram)?;
    let pose = match CannonWords::read(wram)?.movement {
        0 => PowerPose::Standing,
        1 => PowerPose::Running,
        2 => PowerPose::StraightJump,
        5 => PowerPose::Crouch,
        6 => PowerPose::Fall,
        16 => PowerPose::Moonwalk,
        21 => PowerPose::WallStop,
        _ => return Err(unsupported("observed ordinary power pose")),
    };
    let live = super::save_files::Capture::from_record(origin)
        .ok_or_else(|| data_failure(Some(origin.index), "observed profile"))?;
    Ok(game::production::contacts::Power {
        pose,
        active_beams: live.profile.in_use.beams,
        charge: word(wram, 0x0cd0)?,
        hyper: launch::activity(word(wram, 0x0a76)?, 0),
        grapple: launch::activity(word(wram, 0x0d32)?, 0xc4f0),
    })
}

fn watched_callers(wram: &[u8]) -> Result<(), Outcome> {
    if word(wram, 0x0998)? != 8
        || word(wram, 0x09a6)? != 0
        || word(wram, 0x0a42)? != 0xe695
        || word(wram, 0x0d32)? != 0xc4f0
        || word(wram, 0x0a76)? != 0
        || word(wram, 0x09d2)? != 0
    {
        Err(unsupported("watched ordinary weapons caller inputs"))
    } else {
        Ok(())
    }
}

struct CannonWords {
    pose: data::pose::PoseId,
    previous_pose: data::pose::PoseId,
    binding: u16,
    movement: u8,
}

impl CannonWords {
    fn read(wram: &[u8]) -> Result<Self, Outcome> {
        let pose = data::pose::PoseId(word(wram, 0x0a1c)?);
        let previous_pose = data::pose::PoseId(word(wram, 0x0a24)?);
        let binding = word(wram, 0x09b2)?;
        let [movement, _] = word(wram, 0x0a1f)?.to_le_bytes();
        if matches!(movement, 0 | 1 | 2 | 5 | 6 | 16 | 21) {
            Ok(Self {
                pose,
                previous_pose,
                binding,
                movement,
            })
        } else {
            Err(unsupported("independently admitted cannon eligibility"))
        }
    }
}

fn distance(wram: &[u8], at: usize) -> Result<projectiles::MovementDistance, Outcome> {
    Ok(projectiles::MovementDistance {
        whole: word(wram, at)?,
        fraction: projectiles::PixelFraction(word(wram, at.saturating_add(2))?),
    })
}

fn update_input(
    wram: &[u8],
    content: &Content,
    words: &CannonWords,
) -> Result<projectiles::UpdateInput, Outcome> {
    let pending = word(wram, 0x0b5e)?;
    Ok(projectiles::UpdateInput {
        mode: types::weapons::UpdateMode::WithCannon,
        clock: match word(wram, 0x0a78)? {
            0 => projectiles::CannonClock::Running,
            _ => projectiles::CannonClock::Stopped,
        },
        cannon: cannon_input(wram, content, words, pending)?,
        inheritance: inheritance(wram)?,
        camera: projectiles::ScreenOrigin(pair(wram, 0x0911, 0x0915)?),
        room: projectiles::RoomScreens(pair(wram, 0x07a9, 0x07ab)?),
    })
}

fn inheritance(wram: &[u8]) -> Result<projectiles::Inheritance, Outcome> {
    Ok(projectiles::Inheritance {
        left: distance(wram, 0x0daa)?,
        right: distance(wram, 0x0dae)?,
        up: distance(wram, 0x0db2)?,
        down: distance(wram, 0x0db6)?,
        camera_vertical_fraction: projectiles::PixelFraction(word(wram, 0x0da8)?),
    })
}

fn press(wram: &[u8], at: usize, binding: u16) -> Result<projectiles::ShootPress, Outcome> {
    Ok(if word(wram, at)? & binding != 0 {
        projectiles::ShootPress::New
    } else {
        projectiles::ShootPress::None
    })
}

fn pair(wram: &[u8], x: usize, y: usize) -> Result<types::Pair<u16>, Outcome> {
    Ok(types::Pair {
        x: word(wram, x)?,
        y: word(wram, y)?,
    })
}

fn cannon_input(
    wram: &[u8],
    content: &Content,
    words: &CannonWords,
    pending: u16,
) -> Result<projectiles::CannonInput, Outcome> {
    let binding = words.binding;
    Ok(projectiles::CannonInput {
        shoot: if word(wram, 0x008b)? & binding != 0 {
            projectiles::ShootButton::Held
        } else {
            projectiles::ShootButton::Up
        },
        new_press: press(wram, 0x008f, binding)?,
        previous_new_press: press(wram, 0x0e00, binding)?,
        muzzle: content
            .weapons
            .muzzle(words.pose)
            .map_err(|_| data_failure(None, "current muzzle content"))?,
        previous_muzzle: content
            .weapons
            .muzzle(words.previous_pose)
            .map_err(|_| data_failure(None, "previous muzzle content"))?
            .aim,
        muzzle_motion: match words.movement {
            1 => projectiles::MuzzleMotion::Moving,
            _ => projectiles::MuzzleMotion::Stationary,
        },
        pending_aim: if pending == 0 {
            None
        } else {
            Some(heading(pending & 255)?)
        },
        centre: projectiles::SamusCentre(pair(wram, 0x0af6, 0x0afa)?),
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
        .map(|(&bytes, &kind)| data::level::Block::new(u16::from_le_bytes(bytes), kind).kind)
        .collect::<Vec<data::level::BlockKind>>();
    QuietBeamWorld::new(width, height, &cells)
        .map_err(|_| unsupported("weapons terrain production capability"))
}

pub(crate) fn contact_facts(wram: &[u8]) -> Result<collision::ContactFacts, Outcome> {
    Ok(collision::ContactFacts {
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
    })
}

fn opportunity(
    wram: &[u8],
    occurrence: usize,
    slot: u8,
    radius: types::Radius,
) -> Result<DoorOpportunity, Outcome> {
    let offset = usize::from(slot).saturating_mul(64);
    let w = |at: usize| word(wram, at.saturating_add(offset));
    watched_door(wram, offset)?;
    let door = door_contact(wram, offset, radius)?;
    let facts = contact_facts(wram)?;
    Ok(DoorOpportunity {
        occurrence: ActorOccurrence(occurrence),
        actor: ActorSlotIdentity(slot),
        door,
        conditions: collision::ContactConditions {
            actor_updates: facts.actor_updates,
            interactions: facts.interactions,
            samus_time: facts.samus_time,
            enemies_time: facts.enemies_time,
            processing_membership: collision::ProcessingMembership::Present,
            protection_remaining: collision::ProtectionFrames(w(0x0fa0)?),
        },
    })
}

fn watched_door(wram: &[u8], offset: usize) -> Result<(), Outcome> {
    if word(wram, offset.saturating_add(0x0f78))? != 0xe23f
        || !matches!(word(wram, offset.saturating_add(0x0fb4))?, 0 | 1 | 4)
        || word(wram, offset.saturating_add(0x0f88))? & 4 != 0
    {
        Err(unsupported("watched single-box Ceres door actor"))
    } else {
        Ok(())
    }
}

fn door_contact(
    wram: &[u8],
    offset: usize,
    radius: types::Radius,
) -> Result<collision::DoorContact, Outcome> {
    if word(wram, offset.saturating_add(0x0f86))? & 0x0400 != 0 {
        Ok(collision::DoorContact::Passable)
    } else {
        closed_door(wram, offset, radius)
    }
}

fn closed_door(
    wram: &[u8],
    offset: usize,
    radius: types::Radius,
) -> Result<collision::DoorContact, Outcome> {
    let w = |at: usize| word(wram, at.saturating_add(offset));
    match w(0x0f8e)? {
        0 | 0x804d => Ok(collision::DoorContact::WithoutFigure),
        _ => door_box(wram, offset, radius),
    }
}

fn door_box(
    wram: &[u8],
    offset: usize,
    radius: types::Radius,
) -> Result<collision::DoorContact, Outcome> {
    let w = |at: usize| word(wram, at.saturating_add(offset));
    if radius.x != Wrapping(w(0x0f82)?) || radius.y != Wrapping(w(0x0f84)?) {
        Err(unsupported("Ceres door box differs from its species"))
    } else {
        Ok(collision::DoorContact::Box(types::Hitbox {
            centre: types::Pair {
                x: Wrapping(w(0x0f7a)?),
                y: Wrapping(w(0x0f7e)?),
            },
            radius,
        }))
    }
}

fn slot_offset(slot: projectiles::ShotSlot) -> usize {
    slot.into_usize().saturating_mul(2)
}

fn decode(wram: &[u8], content: &Content) -> Result<projectiles::State, Outcome> {
    let initial_state = projectiles::State::newly_created();
    let state = projectiles::State {
        cooldown: projectiles::ShotCooldown(word(wram, 0x0ccc)?),
        count: projectiles::ShotCount(word(wram, 0x0cce)?),
        slots: initial_state
            .slots
            .try_map(|slot, _| observed_slot(wram, slot_offset(slot), content))?,
        ..initial_state
    };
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

#[derive(Clone, Copy)]
struct Retained {
    trail: projectiles::WrappingTimer,
    fraction: types::Pair<projectiles::PixelFraction>,
    pointer: u16,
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
    let retained = Retained {
        trail,
        fraction,
        pointer: w(0x0c40)?,
    };
    if retained.pointer == 0 {
        Ok(projectiles::ShotState::Free {
            trail,
            retained_fraction: fraction,
        })
    } else {
        occupied_slot(wram, offset, content, retained)
    }
}

fn occupied_slot(
    wram: &[u8],
    offset: usize,
    content: &Content,
    retained: Retained,
) -> Result<projectiles::ShotState, Outcome> {
    let direction = word(wram, offset.saturating_add(0x0c04))?;
    if direction & !0x001f != 0 {
        Err(data_failure(None, "weapons direction flags"))
    } else {
        directed_slot(
            wram,
            offset,
            content,
            &Directed {
                retained,
                direction,
            },
        )
    }
}

struct Directed {
    retained: Retained,
    direction: u16,
}

fn directed_slot(
    wram: &[u8],
    offset: usize,
    content: &Content,
    directed: &Directed,
) -> Result<projectiles::ShotState, Outcome> {
    let heading = heading(directed.direction & 15)?;
    let id = clip_id(word(wram, offset.saturating_add(0x0c18))?, heading)?;
    let places = content
        .places
        .clips
        .iter()
        .find(|places| places.id == id)
        .ok_or_else(|| data_failure(None, "weapons clip observation"))?;
    let cursor = clip_cursor(places, directed.retained.pointer)?;
    let body = shot_body(
        wram,
        offset,
        content,
        &BodyParts {
            retained: directed.retained,
            heading,
            id,
            cursor,
            frames: places.frames.len(),
        },
    )?;
    let consumed = if directed.direction & 16 != 0 {
        projectiles::ShotConsumption::Consumed
    } else {
        projectiles::ShotConsumption::Available
    };
    located_shot(id, body, consumed)
}

fn clip_id(
    phase: u16,
    heading: FiringDirection,
) -> Result<assets::projectile::PowerClipId, Outcome> {
    match phase {
        0x8000 => Ok(assets::projectile::PowerClipId::Flight(heading)),
        0x8700 => Ok(assets::projectile::PowerClipId::Impact),
        _ => Err(unsupported("weapons phase observation")),
    }
}

fn clip_cursor(places: &import::projectile::ClipPlaces, pointer: u16) -> Result<usize, Outcome> {
    match places.frames.iter().position(|&at| at == pointer) {
        Some(at) => Ok(at),
        None => end_cursor(places, pointer),
    }
}

fn end_cursor(places: &import::projectile::ClipPlaces, pointer: u16) -> Result<usize, Outcome> {
    if pointer == places.end {
        Ok(places.frames.len())
    } else {
        Err(data_failure(None, "weapons cursor observation"))
    }
}

fn located_shot(
    id: assets::projectile::PowerClipId,
    body: projectiles::ShotBody,
    consumed: projectiles::ShotConsumption,
) -> Result<projectiles::ShotState, Outcome> {
    match (id, consumed) {
        (assets::projectile::PowerClipId::Flight(_), _) => {
            Ok(projectiles::ShotState::Flying { body, consumed })
        }
        (assets::projectile::PowerClipId::Impact, projectiles::ShotConsumption::Consumed) => Err(
            unsupported("occupied impact has unrepresented consumed marker"),
        ),
        (assets::projectile::PowerClipId::Impact, projectiles::ShotConsumption::Available) => {
            Ok(projectiles::ShotState::Impact { body })
        }
    }
}

struct BodyParts {
    retained: Retained,
    heading: FiringDirection,
    id: assets::projectile::PowerClipId,
    cursor: usize,
    frames: usize,
}

fn shot_body(
    wram: &[u8],
    offset: usize,
    content: &Content,
    parts: &BodyParts,
) -> Result<projectiles::ShotBody, Outcome> {
    let w = |at: usize| word(wram, at.saturating_add(offset));
    let fraction = parts.retained.fraction;
    Ok(projectiles::ShotBody {
        kind: projectiles::ShotKind::Beam,
        position: types::Pair {
            x: projectiles::FixedPosition::from_parts(w(0x0b64)?, fraction.x),
            y: projectiles::FixedPosition::from_parts(w(0x0b78)?, fraction.y),
        },
        heading: parts.heading,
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
        trail: parts.retained.trail,
        clip: projectiles::ClipId::PowerBeam(parts.id),
        next_frame: projectiles::ClipFrame::new(parts.cursor, parts.frames)
            .ok_or_else(|| data_failure(None, "weapons cursor relation"))?,
        remaining_hold: projectiles::WrappingTimer(w(0x0c54)?),
        picture: Some(content.picture(w(0x0cb8)?)?),
        trail_appearance: None,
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
    clip: String,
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

fn recorded_slot(shot: &projectiles::ShotState) -> Slot {
    match shot {
        &projectiles::ShotState::Free {
            trail,
            retained_fraction,
        } => Slot::Free {
            trail,
            retained_fraction,
        },
        projectiles::ShotState::Flying { body, .. } => Slot::Flying(RecordedBeam::observed(body)),
        projectiles::ShotState::Impact { body } => Slot::Impact(RecordedBeam::observed(body)),
    }
}

const fn consumed_marker(shot: &projectiles::ShotState) -> projectiles::ShotConsumption {
    match shot {
        &projectiles::ShotState::Flying { consumed, .. } => consumed,
        projectiles::ShotState::Free { .. } | projectiles::ShotState::Impact { .. } => {
            projectiles::ShotConsumption::Available
        }
    }
}

#[derive(serde::Serialize)]
struct WeaponsState {
    cooldown: projectiles::ShotCooldown,
    count: projectiles::ShotCount,
    slots: Vec<Slot>,
}

fn project_shots(state: &projectiles::State) -> Result<Observation, Outcome> {
    let slots = state
        .slots
        .values()
        .map(recorded_slot)
        .collect::<Vec<Slot>>();
    Observation::encoded(
        "weapons.state",
        &WeaponsState {
            cooldown: state.cooldown,
            count: state.count,
            slots,
        },
    )
}

fn project(state: &projectiles::State) -> Result<Vec<Observation>, Outcome> {
    let markers = state
        .slots
        .values()
        .map(consumed_marker)
        .collect::<Vec<projectiles::ShotConsumption>>();
    Ok(Vec::from([
        project_shots(state)?,
        Observation::encoded("contact.consumed-markers", &markers)?,
    ]))
}
