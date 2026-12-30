use actors::shaft::rotation::ShaftRotationMode;
mod effect_pool;
mod effects;
pub(crate) mod indexed;
pub(super) mod overlay_picture;

use super::Frame;
#[cfg(test)]
use super::{Sources, open_rows, read_lock};
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use actors::population::roster::StationActors;
use actors::shaft::overlay::{BurstPoint, ShaftOverlayPhase};
use actors::shaft::rotation::TiltDirection;
use game::production::played::{Outputs, State};
use oracle_record::FrameRecord;

#[cfg(test)]
const HALL: &str = "chain-any-0010-DF8D";
#[cfg(test)]
const SHAFT: &str = "chain-any-0011-DF45";

pub(crate) fn word(record: &FrameRecord, at: usize) -> Result<u16, Outcome> {
    record
        .wram
        .get(at..at.saturating_add(2))
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(Some(record.index), "shaft native word"))
}

struct SlotLayout {
    count: usize,
    stride: usize,
    header: usize,
    cursor: usize,
    x: usize,
    y: usize,
    map: usize,
    timer: usize,
}

const EFFECT_SLOTS: SlotLayout = SlotLayout {
    count: 18,
    stride: 2,
    header: 0x1997,
    cursor: 0x1b47,
    x: 0x1a4b,
    y: 0x1a93,
    map: 0x1b6b,
    timer: 0x1b8f,
};

#[derive(PartialEq, Eq)]
enum EffectHeader {
    Vacant,
    Burst,
    Foreign,
}

impl SlotLayout {
    const BURST_HEADER: u16 = 0xe509;

    fn read(&self, record: &FrameRecord, index: usize, field: usize) -> Result<u16, Outcome> {
        word(
            record,
            field.saturating_add(index.saturating_mul(self.stride)),
        )
    }

    fn header(&self, record: &FrameRecord, index: usize) -> Result<EffectHeader, Outcome> {
        Ok(match self.read(record, index, self.header)? {
            0 => EffectHeader::Vacant,
            Self::BURST_HEADER => EffectHeader::Burst,
            _ => EffectHeader::Foreign,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum Overlay {
    Opening,
    Rumble {
        left: u16,
        wait: u16,
        next: BurstPoint,
    },
    Hidden,
}

fn overlay(record: &FrameRecord) -> Result<Overlay, Outcome> {
    let hidden_bit = word(record, 0x0f86)? & 0x100;
    match (word(record, 0x0fa8)?, hidden_bit) {
        (0xf7bd, 0) => Ok(Overlay::Opening),
        (0xf7dc, 0) => {
            let point = match 4_u16.wrapping_sub(word(record, 0x0fb2)?) % 4 {
                0 => BurstPoint::First,
                1 => BurstPoint::Second,
                2 => BurstPoint::Third,
                _ => BurstPoint::Fourth,
            };
            Ok(Overlay::Rumble {
                left: word(record, 0x0fae)?,
                wait: word(record, 0x0fb0)?,
                next: point,
            })
        }
        (0xf850, 0x100) => Ok(Overlay::Hidden),
        _ => Err(data_failure(Some(record.index), "shaft overlay phase")),
    }
}

pub(super) use actors::shaft::picture::ElevatorAtStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
struct Rotation {
    turning: ShaftRotationMode,
    sample: u16,
    direction: TiltDirection,
    hold: u16,
    matrix: [i16; 4],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Visit {
    None,
    Burst,
    FinalBurst,
}

impl Visit {
    const fn observed(before: Option<Overlay>, after: Overlay) -> Self {
        match (before, after) {
            (
                Some(Overlay::Rumble { wait: 0, .. }),
                Overlay::Rumble {
                    wait: 4,
                    left: ..=4,
                    ..
                },
            ) => Self::FinalBurst,
            (Some(Overlay::Rumble { wait: 0, .. }), Overlay::Rumble { wait: 4, .. }) => Self::Burst,
            _ => Self::None,
        }
    }
}

pub(crate) fn sound_visit(previous: &FrameRecord, current: &FrameRecord) -> Result<Visit, Outcome> {
    Ok(Visit::observed(Some(overlay(previous)?), overlay(current)?))
}

fn rotation(record: &FrameRecord) -> Result<Rotation, Outcome> {
    let track = word(record, 0x07e1)?;
    Ok(Rotation {
        turning: if word(record, 0x093f)? & 0x8000 != 0 {
            ShaftRotationMode::Turning
        } else {
            ShaftRotationMode::Still
        },
        sample: track & 0x7fff,
        direction: if track & 0x8000 == 0 {
            TiltDirection::Forward
        } else {
            TiltDirection::Backward
        },
        hold: word(record, 0x07e3)?,
        matrix: [
            word(record, 0x78)?.cast_signed(),
            word(record, 0x7a)?.cast_signed(),
            word(record, 0x7c)?.cast_signed(),
            word(record, 0x7e)?.cast_signed(),
        ],
    })
}

fn reach(before: &FrameRecord, after: &FrameRecord) -> Result<Option<[u16; 3]>, Outcome> {
    if word(before, 0x0998)? == 8 && word(after, 0x0998)? == 32 {
        Ok(Some([
            word(after, 0x0aa0)?,
            word(after, 0x0723)?,
            word(after, 0x0725)?,
        ]))
    } else {
        Ok(None)
    }
}

pub(super) fn elevator_lock(frame: &Frame<'_>) -> Result<ElevatorAtStart, Outcome> {
    if matches!(word(frame.current, 0x0998)?, 32 | 33)
        && crate::replay::blackout::elevator_room(frame.current)?
            == crate::replay::blackout::Room::Elevator
    {
        Ok(ElevatorAtStart::Locked)
    } else {
        Ok(ElevatorAtStart::Unlocked)
    }
}

pub(crate) const PLACED: &str = "shaft-actors.placed";

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum Placement {
    Retained,
    New,
}

#[derive(Clone, Copy)]
struct Events {
    placement: Placement,
    reach: Option<[u16; 3]>,
    locked: ElevatorAtStart,
}

struct MountedOffset {
    slot: u16,
    offset: types::Pair<i32>,
}

impl MountedOffset {
    const fn bytes(self) -> [u8; 10] {
        let [low, high] = self.slot.to_le_bytes();
        let [x0, x1, x2, x3] = self.offset.x.to_le_bytes();
        let [y0, y1, y2, y3] = self.offset.y.to_le_bytes();
        [low, high, x0, x1, x2, x3, y0, y1, y2, y3]
    }
}

fn fields(
    overlay: Overlay,
    rotation: Rotation,
    mount_offsets: Vec<MountedOffset>,
    events: Events,
) -> Result<Vec<Observation>, Outcome> {
    let part = |name: &str, bytes: Vec<u8>| Observation {
        field: format!("shaft-actors.{name}"),
        bytes,
    };
    let offsets = mount_offsets
        .into_iter()
        .flat_map(MountedOffset::bytes)
        .collect();
    Ok(Vec::from([
        Observation::encoded(PLACED, &events.placement)?,
        part(
            "overlay",
            crate::replay::compare::framed("shaft-actors.overlay", &overlay)?,
        ),
        part("mounted-offsets", offsets),
        Observation::encoded("shaft-actors.rotation", &rotation)?,
        Observation::encoded("shaft-actors.reach", &events.reach)?,
        Observation::encoded("shaft-actors.locked", &events.locked)?,
    ]))
}

fn handoff_reach(
    &flow::modes::HandOn { entry: arrival, .. }: &flow::modes::HandOn<
        actors::shaft::rotation::ElevatorLock,
    >,
) -> [u16; 3] {
    let [fade_delay, fade_count] = arrival.scene_fade;
    [
        u16::from(arrival.hold),
        u16::from(fade_delay),
        u16::from(fade_count),
    ]
}

fn mounted_offset(current: &FrameRecord, slot: u16) -> Result<MountedOffset, Outcome> {
    let at = 0x7010_usize.saturating_add(64_usize.saturating_mul(usize::from(slot)));
    Ok(MountedOffset {
        slot,
        offset: types::Pair {
            x: i32::from(word(current, at)?.cast_signed()),
            y: i32::from(word(current, at.saturating_add(2))?.cast_signed()),
        },
    })
}

pub(crate) fn expected(frame: &Frame<'_>) -> Result<Vec<Observation>, Outcome> {
    let current = frame.current;
    let offsets = (super::steam::slots(&current.wram)?)
        .into_iter()
        .map(|slot| mounted_offset(current, slot))
        .collect::<Result<Vec<MountedOffset>, Outcome>>()?;
    let after = overlay(current)?;
    let placed =
        if after == Overlay::Opening && word(frame.previous, 0x0f78)? != word(current, 0x0f78)? {
            Placement::New
        } else {
            Placement::Retained
        };
    let mut observations = fields(
        after,
        rotation(current)?,
        offsets,
        Events {
            placement: placed,
            reach: reach(frame.previous, current)?,
            locked: elevator_lock(frame)?,
        },
    )?;
    observations.extend(effects::expected(frame, placed, after)?);
    observations.extend(effect_pool::expected(current)?);
    let slots = core::iter::once(0).chain(super::steam::slots(&current.wram)?);
    for slot in slots {
        let offset = 64_usize.wrapping_mul(usize::from(slot));
        observations.push(clock(SlotClock {
            slot: usize::from(slot),
            clock: actors::clock::ActorClock {
                count: word(current, 0xfa4_usize.wrapping_add(offset))?,
                shake: word(current, 0xfa2_usize.wrapping_add(offset))?,
            },
        }));
    }
    Ok(observations)
}

pub(crate) fn actual(
    state: &State,
    outputs: Option<&Outputs>,
) -> Result<Vec<Observation>, Outcome> {
    let Some(shaft) = &state.station.escape_shaft else {
        return Ok(Vec::new());
    };
    let actors = &state.station.actors;
    let head = actors
        .overlay()
        .ok_or_else(|| data_failure(None, "shaft overlay slot"))?;
    let mut observations = fields(
        overlay_of(head.phase),
        rotation_of(shaft)?,
        actors
            .mounted_vents()
            .map(|vent| MountedOffset {
                slot: u16::from(vent.slot.ordinal()),
                offset: vent.occupant.offset.into(),
            })
            .collect(),
        events(shaft, outputs),
    )?;
    observations.extend(effects::actual(
        outputs.and_then(|out| out.station.shaft_actors),
        outputs
            .map(|out| out.effects.as_slice())
            .unwrap_or_default(),
    )?);
    observations.extend(effect_pool::actual(shaft.effects.slots())?);
    observations.extend(clocks(actors).into_iter().map(clock));
    Ok(observations)
}

fn rotation_of(shaft: &game::production::played::shaft::EscapeShaft) -> Result<Rotation, Outcome> {
    let rotation = shaft.rotation;
    Ok(Rotation {
        turning: rotation.mode,
        direction: rotation.direction,
        sample: u16::try_from(rotation.next)
            .map_err(|_| data_failure(None, "shaft rotation sample"))?,
        hold: rotation.hold,
        matrix: rotation.view.matrix,
    })
}

fn events(
    shaft: &game::production::played::shaft::EscapeShaft,
    outputs: Option<&Outputs>,
) -> Events {
    Events {
        placement: placement(outputs),
        reach: outputs
            .and_then(|out| out.blackout_handoff.as_ref())
            .map(handoff_reach),
        locked: shaft.locked,
    }
}

const fn placement(outputs: Option<&Outputs>) -> Placement {
    if matches!(outputs, Some(out) if out.station.shaft_overlay_placement.is_some()) {
        Placement::New
    } else {
        Placement::Retained
    }
}

fn overlay_of(phase: ShaftOverlayPhase) -> Overlay {
    match phase {
        ShaftOverlayPhase::Opening => Overlay::Opening,
        ShaftOverlayPhase::Hidden => Overlay::Hidden,
        ShaftOverlayPhase::Rumbling {
            remaining,
            wait,
            point,
        } => Overlay::Rumble {
            left: u16::from(remaining.get()),
            wait: u16::from(wait.get()),
            next: point,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SlotClock {
    slot: usize,
    clock: actors::clock::ActorClock,
}

pub(super) fn clocks(actors: &StationActors) -> Vec<SlotClock> {
    actors
        .overlay()
        .map(|head| SlotClock {
            slot: 0,
            clock: head.clock,
        })
        .into_iter()
        .chain(actors.mounted_vents().map(|vent| SlotClock {
            slot: vent.slot.index(),
            clock: vent.occupant.clock,
        }))
        .collect()
}

fn clock(SlotClock { slot, clock }: SlotClock) -> Observation {
    Observation {
        field: format!("shaft-actors.clock.{slot}"),
        bytes: clock
            .count
            .to_le_bytes()
            .into_iter()
            .chain(clock.shake.to_le_bytes())
            .collect(),
    }
}

#[cfg(test)]
fn population_failure(cut: u64) -> Outcome {
    data_failure(Some(cut), "shaft population contents")
}

#[cfg(test)]
const fn placed_wait(phase: actors::vent::VentPhase) -> Option<actors::vent::FirstPuffWait> {
    match phase {
        actors::vent::VentPhase::Placed(wait) => Some(wait),
        actors::vent::VentPhase::AwaitingFirstPuff(_) | actors::vent::VentPhase::Playing(_) => None,
    }
}

#[cfg(test)]
fn check_placement(
    sources: &Sources,
    before: &FrameRecord,
    installed: &FrameRecord,
) -> Result<(), Outcome> {
    use import::rom::Rom;
    use shared_random::{RandomNumber, RandomSequence};

    let native_slots = super::steam::slots(&installed.wram)?;
    assert_eq!(native_slots, (2..13).collect::<Vec<_>>());

    let mut random = RandomSequence {
        number: RandomNumber(word(before, 0x05e5)?),
    };
    let mut placed_random = random;
    let image = Rom::new(std::fs::read(&sources.rom).map_err(|_| data_failure(None, "shaft ROM"))?)
        .map_err(|_| data_failure(None, "shaft ROM"))?;
    let assets = crate::replay::cartridge::from_rom(&image)?;
    let vents = super::steam::decode_shaft(&installed.wram, &assets.looks.shaft_vents.programs)?;
    let actors::PopulationAnswer { placement, reply } =
        escape_population(before, installed, &assets, placed_random.number)?;
    for _ in 0..reply.draws {
        let _ = shared_random::advance_random(&mut placed_random);
    }
    check_mounted(installed, &native_slots, &placement, &vents)?;
    for (slot, vent) in (2..).zip(vents) {
        let _ = shared_random::advance_random(&mut random);
        let placed = placed_wait(vent.phase);
        assert_ne!(placed, None, "shaft vent slot {slot} has already run");
        let wait = placed.expect("a placed vent");
        assert_eq!(
            u16::from(wait.runs()),
            1_u16.saturating_add(random.number.0 % 32),
            "shaft vent slot {slot}"
        );
    }
    assert_eq!(word(installed, 0x05e5)?, random.number.0);
    assert_eq!(random, placed_random);
    Ok(())
}

#[cfg(test)]
fn escape_population(
    before: &FrameRecord,
    installed: &FrameRecord,
    assets: &data::assets::Content,
    random: shared_random::RandomNumber,
) -> Result<actors::PopulationAnswer<actors::PopulationPlacement>, Outcome> {
    use actors::population::stage::Stage;
    use data::assets::world::doorways::falling_tile;

    let rooms = &assets.rooms;
    let progress = crate::replay::progress::decode(&before.wram)?;
    let view = crate::replay::shaft_entry::observed(before)?.view;
    let room = rooms
        .world
        .doorway(falling_tile::TO_ELEVATOR)
        .and_then(|doorway| rooms.world.room(doorway.room))
        .ok_or_else(|| population_failure(installed.index))?;
    let version = super::seed::version_choice(room, Some(falling_tile::TO_ELEVATOR), &progress)
        .and_then(|choice| room.selected(choice))
        .ok_or_else(|| population_failure(installed.index))?;
    let _ = view;
    let population = actors::Population {
        entries: version.population.clone(),
        random,
    };
    let colours = game::content::loader::ceres_colours(&rooms.actors)
        .map_err(|_| population_failure(installed.index))?;
    let answer = actors::answer_population(
        &population,
        actors::population::roster::StationProgress {
            stage: Stage::Escape,
            ridley: actors::bosses::ridley::outcome::CeresDefeat::MainBoss
                .outcome(&progress.defeated),
        },
        &colours,
        &assets.looks.door_program,
    )
    .expect("shaft population unsupported");
    Ok(answer)
}

#[cfg(test)]
fn check_mounted(
    installed: &FrameRecord,
    native_slots: &[u16],
    placing: &actors::PopulationPlacement,
    vents: &[actors::vent::Vent],
) -> Result<(), Outcome> {
    use core::num::Wrapping;
    use types::Pair;

    let mounted: Vec<actors::vent::Vent> = placing
        .actors
        .mounted_vents()
        .map(|mounted| mounted.occupant.vent)
        .collect();
    let anchor = placing.actors.overlay().map(|head| head.anchor);
    assert_eq!(
        placing
            .actors
            .mounted_vents()
            .map(|vent| u16::from(vent.slot.ordinal()))
            .collect::<Vec<u16>>(),
        native_slots
    );
    assert_eq!(mounted, vents);
    for placed in placing.actors.mounted_vents() {
        check_mount_tag(
            installed,
            u16::from(placed.slot.ordinal()),
            &placed.occupant.vent,
        )?;
    }
    assert_eq!(
        anchor,
        Some(Pair {
            x: Wrapping(word(installed, 0x0f7a)?),
            y: Wrapping(word(installed, 0x0f7e)?),
        })
    );
    Ok(())
}

#[cfg(test)]
fn check_mount_tag(
    installed: &FrameRecord,
    slot: u16,
    vent: &actors::vent::Vent,
) -> Result<(), Outcome> {
    use crate::source::{ENEMY_DATA, ENEMY_PARAMETER_1};
    let tag = ENEMY_DATA
        .word(ENEMY_PARAMETER_1, slot)
        .and_then(|field| field.read(&installed.wram))
        .map_err(|_| data_failure(Some(installed.index), "shaft mount tag"))?;
    let expected = match vent.facing {
        actors::vent::puff::VentFacing::Left => Some(4),
        actors::vent::puff::VentFacing::Right => Some(5),
        actors::vent::puff::VentFacing::Up | actors::vent::puff::VentFacing::Down => None,
    };
    assert_ne!(
        expected, None,
        "shaft vent slot {slot} has nonhorizontal facing"
    );
    assert_eq!(Some(tag), expected, "shaft vent slot {slot} mounted tag");
    Ok(())
}

#[cfg(test)]
fn check_physical(current: &FrameRecord, state: &Rotation, cut: u64) {
    let [aa, bb, cc, dd, pivot_x, pivot_y] = current.ppu.m7;
    assert_eq!(
        [aa, bb, cc, dd],
        state.matrix,
        "shaft physical matrix {cut}"
    );
    assert_eq!(
        (pivot_x, pivot_y),
        (128, 1008),
        "shaft physical pivot {cut}"
    );
}

#[cfg(test)]
fn turn_shaft(
    shaft: &mut super::rows::Rows,
    Turning {
        previous,
        reached,
        sample_reads: reads,
    }: Turning,
    cut: u64,
) -> Result<Turning, Outcome> {
    let current = shaft.record(cut)?;
    assert_eq!(
        current.video_frame,
        previous.video_frame.wrapping_add(1),
        "shaft video join {cut}"
    );
    let state = rotation(&current)?;
    check_physical(&current, &state, cut);
    let sample_reads = if rotation(&previous)?.sample == state.sample {
        reads
    } else {
        reads.saturating_add(1)
    };
    let reach_payload = reach(&previous, &current)?;
    if let Some(payload) = reach_payload {
        assert_eq!(state.turning, ShaftRotationMode::Turning);
        assert_eq!(payload, [60, 0, 0]);
    }
    Ok(Turning {
        previous: current,
        reached: reached
            .into_iter()
            .chain(reach_payload.map(|_| cut))
            .collect(),
        sample_reads,
    })
}

#[cfg(test)]
struct Turning {
    previous: FrameRecord,
    reached: Vec<u64>,
    sample_reads: usize,
}

#[cfg(test)]
fn check_first_rumble(hall: &mut super::rows::Rows) -> Result<(), Outcome> {
    let before_first = hall.record(238)?;
    let first = hall.record(239)?;
    let published = hall.record(240)?;
    assert_eq!(
        super::tests::nmi_kind(&before_first),
        Some(oracle_record::NmiKind::Requested)
    );
    assert_ne!(
        super::tests::nmi_kind(&first),
        Some(oracle_record::NmiKind::Requested)
    );
    assert_eq!(
        super::tests::nmi_kind(&published),
        Some(oracle_record::NmiKind::Requested)
    );
    assert_eq!(overlay(&before_first)?, Overlay::Opening);
    assert_eq!(
        overlay(&first)?,
        Overlay::Rumble {
            left: 48,
            wait: 0,
            next: BurstPoint::First
        }
    );

    assert_eq!(overlay(&first)?, overlay(&published)?);
    Ok(())
}

#[test]
#[ignore = "pinned record cache"]
fn shaft_native_cuts_preserve_placement_and_reach() -> Result<(), Outcome> {
    use super::platform::ActorFetch;
    use super::{platform::actor_fetch, tests};

    let sources: Sources = tests::sources();
    let lock = read_lock(&sources)?;
    let mut hall = open_rows(&sources, &lock, HALL)?;
    let before = hall.record(224)?;
    let installed = hall.record(225)?;
    assert_eq!(actor_fetch(&installed), ActorFetch::Place);
    assert_eq!(overlay(&installed)?, Overlay::Opening);
    check_placement(&sources, &before, &installed)?;

    check_first_rumble(&mut hall)?;

    let mut shaft = open_rows(&sources, &lock, SHAFT)?;
    let turned = (0..=239).try_fold(
        Turning {
            previous: hall.record(278)?,
            reached: Vec::new(),
            sample_reads: 0,
        },
        |turning, cut| turn_shaft(&mut shaft, turning, cut),
    )?;
    assert_eq!(turned.sample_reads, 27);
    assert_eq!(turned.reached, [164]);
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn escape_shaft_from_boot_and_room_origin() -> Result<(), Outcome> {
    let sources = super::tests::sources();
    for (row, first, last) in [
        ("any-power-on", 0_u64, 13237_u64),
        ("chain-any-0010-DF8D", 0, 444),
        ("chain-any-0006-E0B5", 1690, 3075),
        ("chain-any-0006-E0B5", 1270, 3075),
    ] {
        let report = super::play(&sources, row, first, last)?;
        assert_eq!(report.stop, super::Stop::End, "{row} from {first}");
        assert_eq!(
            report.held,
            last.saturating_sub(first),
            "{row} from {first}"
        );
    }
    Ok(())
}
