use super::compare::Observation;
use super::index::{Borrowed, Case};
use super::intro_sources::{self, Join};
use super::played::platform::{Controller, is_finished, is_polled};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader,
};
use super::result::Outcome;
use super::{Sources, appearance, data_failure, health_tail, movement};
use crate::source::{self, WramWord};
use ::rooms::intro_rooms::state::{CollisionGrid, GridSize};
use core::num::Wrapping;
use data::assets::intro::{self, BACKED_CELLS};
use data::assets::samus::map;
use data::level::{Block, cell};
use data::pose::PoseId;
use game::production::{
    Production, Rules, SceneContent, System,
    played::{front_end::Actors, intro_rooms},
};

use hud::{Ammo, Selectable, Selection};
use oracle_record::FrameRecord;
use player::pose::Pose;
use scenes::intro::state::FightVisibility;
use types::options::SpecialSetting;
use types::{Buttons, Pair, Position};

const ACTOR_FIELDS: usize = 18;

fn expected(record: &oracle_record::FrameRecord) -> Result<ExpectedCut, Outcome> {
    let wram = &record.wram;
    let GridReading { size, cells } = recorded_grid(wram)?;
    let fields: Vec<Observation> = grid_fields(size, cells)
        .into_iter()
        .chain(ActorView::read(wram)?.observations()?)
        .chain([clock(word(wram, source::NMI_FRAME_COUNTER)?)])
        .collect();
    Ok(ExpectedCut {
        semantics: fields.clone(),
        semantic_count: fields.len(),
        fields,
        output_count: 0,
        replies: 0,
    })
}

fn interrupted_setup(
    seed: &FrameRecord,
    pending: &FrameRecord,
    done: &FrameRecord,
    starting_room: intro_rooms::RoomStart,
) -> Result<(), Outcome> {
    if super::played::intro::waiting_room(&seed.wram)? != Some(starting_room)
        || !is_finished(seed)
        || is_finished(pending)
        || !is_finished(done)
    {
        Err(data_failure(
            Some(seed.index),
            "intro page and interrupted setup",
        ))
    } else {
        Ok(())
    }
}

fn consecutive_video(
    seed: &FrameRecord,
    pending: &FrameRecord,
    done: &FrameRecord,
) -> Result<(), Outcome> {
    if [pending.video_frame, done.video_frame]
        == [
            seed.video_frame.wrapping_add(1),
            seed.video_frame.wrapping_add(2),
        ]
    {
        Ok(())
    } else {
        Err(data_failure(None, "intro room consecutive video cuts"))
    }
}

fn latched_press(seed: &FrameRecord, starting_room: intro_rooms::RoomStart) -> Result<(), Outcome> {
    if starting_room == intro_rooms::RoomStart::Fight {
        let latch = Controller::seeded(&seed.wram)?;
        let oracle_record::Pad(pad) = seed.pad;
        if is_polled(seed) && latch.held == pad && latch.pressed != 0 {
            Ok(())
        } else {
            Err(data_failure(Some(seed.index), "intro fight latched press"))
        }
    } else {
        Ok(())
    }
}

pub(crate) fn admit(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    match &case.intro_join {
        Some(Join::Room { scene, records }) => {
            let &starting_room = scene;
            admit_room(case, sources, starting_room, records)
        }
        _ => Err(data_failure(None, "intro room sources")),
    }
}

fn admit_room(
    case: &Case<Borrowed>,
    sources: &Sources,
    starting_room: intro_rooms::RoomStart,
    records: &intro_sources::Segment,
) -> Result<AdmittedCase, Outcome> {
    let lock = super::read_lock(sources)?;
    let intro_sources::RecordedRun { mut rows, seed } =
        intro_sources::origin(case, sources, &lock)?;
    let origin = seed.index;
    let first = origin
        .checked_add(1)
        .ok_or_else(|| data_failure(Some(origin), "intro first turn"))?;
    let last = records.qualify(&mut rows, first)?;
    let pending = rows.record(first)?;
    let done = rows.record(last)?;
    qualified_opening(&seed, &pending, &done, starting_room)?;
    let rooms = room_production(&seed.wram, sources, origin)?;
    let setup = opportunity(&seed.wram, &pending, starting_room, origin)?;
    let completion = intro_rooms::Opportunity {
        start: None,
        cut: room_cut(&done),
        ..setup
    };
    Ok(AdmittedCase {
        production: rooms.production,
        actual: ActualReader::IntroRooms {
            missiles: rooms.missiles,
        },
        schedule: Vec::from([first, last]),
        inputs: InputReader::IntroRooms(CutTape::new(
            first,
            ::std::vec::Vec::from([setup, completion]),
        )),
        expected: ExpectedReader::RecordedCuts(CutTape::new(
            first,
            Vec::from([expected(&pending)?, expected(&done)?]),
        )),
    })
}

fn qualified_opening(
    seed: &FrameRecord,
    pending: &FrameRecord,
    done: &FrameRecord,
    starting_room: intro_rooms::RoomStart,
) -> Result<(), Outcome> {
    interrupted_setup(seed, pending, done, starting_room)?;
    consecutive_video(seed, pending, done)?;
    latched_press(seed, starting_room)
}

struct RoomProduction {
    production: Production,
    missiles: u16,
}

fn room_production(
    previous: &[u8],
    sources: &Sources,
    origin: u64,
) -> Result<RoomProduction, Outcome> {
    let clock = word(previous, source::NMI_FRAME_COUNTER)?;
    let imported = super::ordinary::Content::load(&sources.rom)?;
    let rooms = room_content(&imported.assets)?;
    let appearance = imported.appearance;
    let actor = actor(previous, &appearance)?;
    let missiles = ActorView::read(previous)?.missiles;
    let production_content = game::production::Content {
        movement: Some(Box::new(imported.movement)),
        appearance: Some(Box::new(appearance.model)),
        scene: Some(SceneContent::IntroRooms(Box::new(rooms))),
        ..game::production::Content::default()
    };
    let seeded = intro_rooms::Scoped::seed(actor, backed_grid(previous)?, clock);
    let production = Production::admit_world(
        seeded,
        types::set_of([System::Scene]),
        production_content,
        Rules::default(),
    )
    .map_err(|_| data_failure(Some(origin), "intro room production admission"))?;
    Ok(RoomProduction {
        production,
        missiles,
    })
}

fn opportunity(
    previous: &[u8],
    pending: &FrameRecord,
    starting_room: intro_rooms::RoomStart,
    origin: u64,
) -> Result<intro_rooms::Opportunity, Outcome> {
    let waiting = byte(previous, 0x0644)?.wrapping_sub(byte(previous, 0x0645)?) & 15;
    Ok(intro_rooms::Opportunity {
        start: Some(starting_room),
        cut: room_cut(pending),
        pad: intro_rooms::DemoPad::default(),
        phase: super::playback::room_entry_phase(&pending.wram)?,
        stock_at_start: super::hud::stock_at_start(&pending.wram)?,
        items: movement::items(word(previous, source::EQUIPPED_ITEMS)?),
        sounds_waiting: sound::SoundsWaiting::new(waiting)
            .ok_or_else(|| data_failure(Some(origin), "appearance sound queue count"))?,
        charge: appearance::charge(previous)?,
        hurt: appearance::hurt(previous)?,
    })
}

fn missing_collision_content() -> Outcome {
    data_failure(None, "intro room collision content")
}

pub(crate) fn room_content(
    assets: &data::assets::Content,
) -> Result<intro_rooms::Content, Outcome> {
    let intro = &assets.scenes.intro_rooms;
    let flashbacks =
        game::content::loader::flashback_rooms(intro).map_err(|_| missing_collision_content())?;
    let loader = game::content::loader::loader_content(&assets.rooms, flashbacks)
        .map_err(|_| missing_collision_content())?;
    Ok(intro_rooms::Content::new(&loader))
}

pub(crate) fn actor(
    wram: &[u8],
    content: &appearance::Content,
) -> Result<intro_rooms::Actor<Box<projectiles::State>>, Outcome> {
    let observed = ActorView::read(wram)?;
    let samus = super::played::samus::seed(wram, content)?;
    let shots = projectiles::State {
        cooldown: projectiles::ShotCooldown(observed.cooldown),
        count: projectiles::ShotCount(observed.shots),
        slots: enum_map::EnumMap::try_from_fn(|slot| recorded_free_shot(wram, slot))?,
        exhaust: std::array::repeat(projectiles::ExhaustSlot::Free),
    };
    Ok(intro_rooms::Actor {
        samus,
        health: health_tail::decode(wram, None)?,
        shots: Box::new(shots),
        carry: intro_rooms::ActorCarry {
            selection: observed.selected.recognized()?,
            demo: observed.demo,
        },
        turns: player::intro_turns::IntroTurnsState {
            radius: observed.radius,
            poses: player::intro_turns::PoseHistory {
                last: observed.prior_pose,
                older: observed.older_pose,
            },
            previous_centre: observed.previous,
        },
    })
}

fn recorded_free_shot(
    wram: &[u8],
    slot: projectiles::ShotSlot,
) -> Result<projectiles::ShotState, Outcome> {
    let index = enum_map::Enum::into_usize(slot);
    let w = |at: usize| {
        raw_word(
            wram,
            at.saturating_add(index.saturating_mul(2)),
            "intro room prior shot slot",
        )
    };
    if w(0x0c40)? != 0 {
        Err(Outcome::Unsupported {
            cut: None,
            dependency: "intro room active prior shot".into(),
        })
    } else {
        Ok(projectiles::ShotState::Free {
            trail: projectiles::WrappingTimer(w(0x0c90)?),
            retained_fraction: Pair {
                x: projectiles::PixelFraction(w(0x0b8c)?),
                y: projectiles::PixelFraction(w(0x0ba0)?),
            },
        })
    }
}

fn word(wram: &[u8], at: WramWord) -> Result<u16, Outcome> {
    at.read(wram).map_err(|_| data_failure(None, at.name))
}

fn raw_word(wram: &[u8], at: usize, name: &str) -> Result<u16, Outcome> {
    wram.get(at..)
        .and_then(|tail| tail.first_chunk::<2>())
        .copied()
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, name))
}

fn byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "intro room record byte"))
}

fn pose(id: u16) -> Result<Pose, Outcome> {
    map::key_of(PoseId(id)).ok_or_else(|| data_failure(None, "intro room prior pose"))
}

struct CellReading {
    word: u16,
    mark: u8,
}

struct GridReading {
    size: GridSize,
    cells: Vec<CellReading>,
}

fn recorded_grid(wram: &[u8]) -> Result<GridReading, Outcome> {
    let size = GridSize {
        columns: word(wram, source::ROOM_BLOCK_WIDTH)?,
        rows: word(wram, source::ROOM_BLOCK_HEIGHT)?,
    };
    let words = source::LEVEL_DATA
        .read(wram)
        .ok()
        .and_then(|level| level.get(..BACKED_CELLS.saturating_mul(2)))
        .and_then(|level| match level.as_chunks::<2>() {
            (chunks, []) => chunks.first_chunk::<BACKED_CELLS>(),
            (_, [_, ..]) => None,
        })
        .ok_or_else(|| data_failure(None, "level data mirror"))?;
    let marks = source::BTS
        .read(wram)
        .ok()
        .and_then(|marks| marks.first_chunk::<BACKED_CELLS>())
        .ok_or_else(|| data_failure(None, "cell mark mirror"))?;
    let cells = words
        .iter()
        .zip(marks)
        .map(|(&word, &mark)| CellReading {
            word: u16::from_le_bytes(word),
            mark,
        })
        .collect();
    Ok(GridReading { size, cells })
}

fn backed_grid(wram: &[u8]) -> Result<CollisionGrid, Outcome> {
    let GridReading { size, cells } = recorded_grid(wram)?;
    let mapped_cells = cells
        .into_iter()
        .map(|CellReading { word, mark }| intro::loaded_cell(Block::new(word, mark), mark))
        .collect::<Option<Vec<types::room_cell::RoomCell>>>()
        .ok_or_else(|| data_failure(None, "level data mirror"))?;
    Ok(CollisionGrid {
        size,
        cells: mapped_cells,
    })
}

fn cell_reading(cell: &types::room_cell::RoomCell) -> Result<CellReading, Outcome> {
    let mark = cell::packed_mark(&cell.mark, None)
        .ok_or_else(|| data_failure(None, "intro room cell mark"))?;
    Ok(CellReading {
        word: cell::word(cell.kind, cell.look),
        mark,
    })
}

fn grid(grid: &CollisionGrid) -> Result<Vec<Observation>, Outcome> {
    let cells = grid
        .cells
        .iter()
        .map(cell_reading)
        .collect::<Result<Vec<CellReading>, Outcome>>()?;
    Ok(grid_fields(grid.size, cells))
}

fn grid_fields(size: GridSize, cells: Vec<CellReading>) -> Vec<Observation> {
    [
        Observation::quantity("intro-room.width", i64::from(size.columns)),
        Observation::quantity("intro-room.height", i64::from(size.rows)),
    ]
    .into_iter()
    .chain(
        cells
            .into_iter()
            .enumerate()
            .flat_map(|(index, cell)| cell_fields(index, cell)),
    )
    .collect()
}

fn cell_fields(index: usize, CellReading { word, mark }: CellReading) -> [Observation; 2] {
    [
        Observation::quantity(&format!("intro-room.cell.{index}"), i64::from(word)),
        Observation::quantity(&format!("intro-room.mark.{index}"), i64::from(mark)),
    ]
}

fn clock(count: u16) -> Observation {
    Observation::quantity("intro-room.finished-frames", i64::from(count))
}

#[derive(serde::Serialize)]
enum ObservedSelection {
    Recognized(Selection),
    Unrecognized(u16),
}

impl ObservedSelection {
    fn recognized(self) -> Result<Selection, Outcome> {
        match self {
            Self::Recognized(selection) => Ok(selection),
            Self::Unrecognized(_) => Err(data_failure(None, "intro room prior item selection")),
        }
    }
}

impl ObservedSelection {
    const fn recorded(word: u16) -> Self {
        match word {
            0 => Self::Recognized(Selection::None),
            1 => Self::Recognized(Selection::Item(Selectable::Ammo(Ammo::Missiles))),
            value => Self::Unrecognized(value),
        }
    }
}

struct ActorView {
    centre: Position,
    previous: Position,
    pose: Pose,
    prior_pose: Pose,
    older_pose: Pose,
    radius: types::Radius,
    step: u16,
    hold: u16,
    selected: ObservedSelection,
    missiles: u16,
    energy: u16,
    demo: intro_rooms::DemoPad,
    cooldown: u16,
    shots: u16,
}

fn actor_position(wram: &[u8], at: usize) -> Result<Position, Outcome> {
    let w = |offset| raw_word(wram, offset, "intro room actor");
    Ok(Position {
        x: types::fixed(Wrapping(w(at)?), w(at.saturating_add(2))?),
        y: types::fixed(Wrapping(w(at.saturating_add(4))?), w(at.saturating_add(6))?),
    })
}

impl ActorView {
    fn read(wram: &[u8]) -> Result<Self, Outcome> {
        let w = |at| raw_word(wram, at, "intro room actor");
        Ok(Self {
            centre: actor_position(wram, 0x0af6)?,
            previous: actor_position(wram, 0x0b10)?,
            pose: pose(w(0x0a1c)?)?,
            prior_pose: pose(w(0x0a20)?)?,
            older_pose: pose(w(0x0a24)?)?,
            radius: Pair {
                x: Wrapping(w(0x0afe)?),
                y: Wrapping(w(0x0b00)?),
            },
            step: w(0x0a96)?,
            hold: w(0x0a94)?,
            selected: ObservedSelection::recorded(w(0x09d2)?),
            missiles: w(0x09c6)?,
            energy: w(0x09c2)?,
            demo: intro_rooms::DemoPad {
                held: movement::pad(w(0x0a84)?),
                pressed: movement::pad(w(0x0a86)?),
            },
            cooldown: w(0x0ccc)?,
            shots: w(0x0cce)?,
        })
    }

    fn observations(&self) -> Result<[Observation; ACTOR_FIELDS], Outcome> {
        let quantity =
            |field, value| Observation::quantity(&format!("intro-room.actor.{field}"), value);
        let Pair {
            x: Wrapping(centre_x),
            y: Wrapping(centre_y),
        } = self.centre;
        let Pair {
            x: Wrapping(previous_x),
            y: Wrapping(previous_y),
        } = self.previous;
        let Pair {
            x: Wrapping(radius_x),
            y: Wrapping(radius_y),
        } = self.radius;
        let intro_rooms::DemoPad {
            held: Buttons(held),
            pressed: Buttons(pressed),
        } = self.demo;
        Ok([
            quantity("centre.x", i64::from(centre_x)),
            quantity("centre.y", i64::from(centre_y)),
            quantity("previous.x", i64::from(previous_x)),
            quantity("previous.y", i64::from(previous_y)),
            Observation::encoded("intro-room.actor.pose", &self.pose)?,
            Observation::encoded("intro-room.actor.prior-pose", &self.prior_pose)?,
            Observation::encoded("intro-room.actor.older-pose", &self.older_pose)?,
            quantity("radius.x", i64::from(radius_x)),
            quantity("radius.y", i64::from(radius_y)),
            quantity("clip-step", i64::from(self.step)),
            quantity("clip-hold", i64::from(self.hold)),
            Observation::encoded("intro-room.actor.selected", &self.selected)?,
            quantity("missiles", i64::from(self.missiles)),
            quantity("energy", i64::from(self.energy)),
            quantity("demo-held", i64::from(held)),
            quantity("demo-pressed", i64::from(pressed)),
            quantity("shot-cooldown", i64::from(self.cooldown)),
            quantity("shot-count", i64::from(self.shots)),
        ])
    }
}

pub(crate) fn actual(production: &Production, missiles: u16) -> Result<Vec<Observation>, Outcome> {
    let missing = || data_failure(None, "intro room owned scope");
    let world = production.world();
    let Some(game::ModeState::Intro(game::IntroState::Rooms(state))) = &world.mode else {
        return Err(missing());
    };
    let backed = state
        .grid()
        .ok_or_else(|| data_failure(None, "intro room mirror scope"))?;
    let mut fields = grid(backed)?;
    let movement = world.movement.as_ref().ok_or_else(missing)?;
    let appearance = world.appearance.as_ref().ok_or_else(missing)?;
    let energy = state.energy();
    let shots = world.projectiles.as_deref().ok_or_else(missing)?;
    fields.extend(actor_fields(
        movement,
        appearance,
        shots,
        ActorRoom {
            energy,
            selection: state.carry.selection,
            demo: state.carry.demo,
            turns: state.turns,
            missiles,
        },
    )?);
    fields.push(clock(state.finished_frames));
    Ok(fields)
}

#[cfg(test)]
pub(crate) struct DiscoveryActor {
    pub(crate) centre: Position,
    pub(crate) pad: intro_rooms::DemoPad,
}

#[cfg(test)]
pub(crate) fn discovery_actor(wram: &[u8]) -> Result<DiscoveryActor, Outcome> {
    let recorded = ActorView::read(wram)?;
    Ok(DiscoveryActor {
        centre: recorded.centre,
        pad: recorded.demo,
    })
}

struct ActorRoom {
    energy: types::WholeEnergy,
    selection: Selection,
    demo: intro_rooms::DemoPad,
    turns: player::intro_turns::IntroTurnsState,
    missiles: u16,
}

fn actor_fields(
    movement: &player::movement::Samus,
    appearance: &player::appearance::Appearance,
    shots: &projectiles::State,
    ActorRoom {
        energy,
        selection,
        demo,
        turns,
        missiles,
    }: ActorRoom,
) -> Result<[Observation; ACTOR_FIELDS], Outcome> {
    let player::appearance::Step(step) = appearance.animation.progress.step();
    let player::appearance::Frames(hold) = appearance.animation.progress.time_left();
    let selected = match selection {
        selected @ (Selection::None | Selection::Item(Selectable::Ammo(Ammo::Missiles))) => {
            Ok(ObservedSelection::Recognized(selected))
        }
        Selection::Item(_) | Selection::OneShot(_) => {
            Err(data_failure(None, "intro room played item selection"))
        }
    }?;
    ActorView {
        centre: movement.position,
        previous: turns.previous_centre,
        pose: movement.pose,
        prior_pose: turns.poses.last,
        older_pose: turns.poses.older,
        radius: turns.radius,
        step: u16::from(step),
        hold: u16::from(hold),
        selected,
        missiles,
        energy: energy.get(),
        demo,
        cooldown: shots.cooldown.frames(),
        shots: shots.count.active_shots(),
    }
    .observations()
}

#[derive(serde::Serialize)]
enum ActorAdmission {
    Waiting,
    Admitted,
}

enum InventoryField {
    CurrentEnergy,
    EnergyCapacity,
    CurrentMissiles,
    MissileCapacity,
    SuperMissiles,
    SuperMissileCapacity,
    PowerBombs,
    PowerBombCapacity,
    ReserveEnergy,
    ReserveCapacity,
    OwnedItems,
    EquippedItems,
    OwnedBeams,
    EquippedBeams,
}

impl InventoryField {
    const fn label(&self) -> &'static str {
        match self {
            Self::CurrentEnergy => "intro-actor.current-energy",
            Self::EnergyCapacity => "intro-actor.energy-capacity",
            Self::CurrentMissiles => "intro-actor.current-missiles",
            Self::MissileCapacity => "intro-actor.missile-capacity",
            Self::SuperMissiles => "intro-actor.super-missiles",
            Self::SuperMissileCapacity => "intro-actor.super-missile-capacity",
            Self::PowerBombs => "intro-actor.power-bombs",
            Self::PowerBombCapacity => "intro-actor.power-bomb-capacity",
            Self::ReserveEnergy => "intro-actor.reserve-energy",
            Self::ReserveCapacity => "intro-actor.reserve-capacity",
            Self::OwnedItems => "intro-actor.owned-items",
            Self::EquippedItems => "intro-actor.equipped-items",
            Self::OwnedBeams => "intro-actor.owned-beams",
            Self::EquippedBeams => "intro-actor.equipped-beams",
        }
    }

    const fn address(&self) -> usize {
        match self {
            Self::CurrentEnergy => 0x09c2,
            Self::EnergyCapacity => 0x09c4,
            Self::CurrentMissiles => 0x09c6,
            Self::MissileCapacity => 0x09c8,
            Self::SuperMissiles => 0x09ca,
            Self::SuperMissileCapacity => 0x09cc,
            Self::PowerBombs => 0x09ce,
            Self::PowerBombCapacity => 0x09d0,
            Self::ReserveEnergy => 0x09d6,
            Self::ReserveCapacity => 0x09d4,
            Self::OwnedItems => 0x09a4,
            Self::EquippedItems => 0x09a2,
            Self::OwnedBeams => 0x09a8,
            Self::EquippedBeams => 0x09a6,
        }
    }
}

struct InventoryRow {
    field: InventoryField,
    value: u16,
}

impl InventoryRow {
    const fn new(field: InventoryField, value: u16) -> Self {
        Self { field, value }
    }
}

fn recorded_actor(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    let raw = |address| raw_word(wram, address, "intro actor entry");
    let quantity = Observation::quantity;
    let protection = quantity("intro-actor.protection", i64::from(raw(0x18a8)?));
    let push_hold = quantity("intro-actor.push-hold", i64::from(raw(0x18aa)?));
    let view = ActorView::read(wram)?.observations()?;
    let cannon_delay = quantity(
        "intro-actor.cannon-delay",
        2_i64.saturating_sub(i64::from(raw(0x0aaa)?)),
    );
    let saved = recorded_controls(wram, "intro-actor.saved-buttons", 0x0d82)?;
    Ok([protection, push_hold]
        .into_iter()
        .chain(view)
        .chain([cannon_delay, saved])
        .collect())
}

fn inventory_rows(actors: &Actors) -> Result<[InventoryRow; 14], Outcome> {
    use types::supplies::Ammo;

    let health = actors
        .energy()
        .ok_or_else(|| data_failure(None, "intro actor energy"))?;
    let missiles = actors.ammunition(Ammo::Missiles);
    let super_missiles = actors.ammunition(Ammo::SuperMissiles);
    let power_bombs = actors.ammunition(Ammo::PowerBombs);
    let reserves = actors.reserves();
    let [owned_items, owned_beams] = game::exact::save_files::gear_words(&actors.owned);
    let [equipped_items, equipped_beams] = game::exact::save_files::gear_words(&actors.gear);
    Ok([
        InventoryRow::new(InventoryField::CurrentEnergy, health.count),
        InventoryRow::new(InventoryField::EnergyCapacity, health.capacity),
        InventoryRow::new(InventoryField::CurrentMissiles, missiles.count),
        InventoryRow::new(InventoryField::MissileCapacity, missiles.capacity),
        InventoryRow::new(InventoryField::SuperMissiles, super_missiles.count),
        InventoryRow::new(
            InventoryField::SuperMissileCapacity,
            super_missiles.capacity,
        ),
        InventoryRow::new(InventoryField::PowerBombs, power_bombs.count),
        InventoryRow::new(InventoryField::PowerBombCapacity, power_bombs.capacity),
        InventoryRow::new(InventoryField::ReserveEnergy, reserves.count),
        InventoryRow::new(InventoryField::ReserveCapacity, reserves.capacity),
        InventoryRow::new(InventoryField::OwnedItems, owned_items),
        InventoryRow::new(InventoryField::EquippedItems, equipped_items),
        InventoryRow::new(InventoryField::OwnedBeams, owned_beams),
        InventoryRow::new(InventoryField::EquippedBeams, equipped_beams),
    ])
}

const fn played_admission(actors: &Actors) -> ActorAdmission {
    match &actors.rooms {
        None => ActorAdmission::Waiting,
        Some(_) => ActorAdmission::Admitted,
    }
}

fn recorded_moonwalk(wram: &[u8]) -> Result<SpecialSetting, Outcome> {
    Ok(match raw_word(wram, 0x09e4, "intro actor entry")? {
        0 => SpecialSetting::Off,
        _ => SpecialSetting::On,
    })
}

pub(crate) fn opening_fields(
    actors: &Actors,
    wram: &[u8],
) -> Result<crate::replay::compare::ObservationLanes<Vec<Observation>>, Outcome> {
    let recorded = match raw_word(wram, 0x0a44, "intro actor entry")? {
        0 => ActorAdmission::Waiting,
        _ => ActorAdmission::Admitted,
    };
    let played = played_admission(actors);
    let started = crate::replay::compare::ObservationLanes {
        expected: Observation::encoded("intro-actor.started", &recorded)?,
        actual: Observation::encoded("intro-actor.started", &played)?,
    };
    let recorded_fields = if matches!(recorded, ActorAdmission::Admitted) {
        recorded_actor(wram)?
    } else {
        Vec::new()
    };
    let played_fields = match &actors.rooms {
        Some(room) => played_active_actor(actors, room)?,
        None => Vec::new(),
    };
    let inventory = inventory_lanes(actors, wram)?;
    let [moonwalks, buttons] = setting_lanes(actors, wram)?;
    let expected = std::iter::once(started.expected)
        .chain(recorded_fields)
        .chain(inventory.expected)
        .chain([moonwalks.expected, buttons.expected])
        .collect();
    let actual = std::iter::once(started.actual)
        .chain(played_fields)
        .chain(inventory.actual)
        .chain([moonwalks.actual, buttons.actual])
        .collect();
    Ok(crate::replay::compare::ObservationLanes { expected, actual })
}

fn inventory_lanes(
    actors: &Actors,
    wram: &[u8],
) -> Result<crate::replay::compare::ObservationLanes<Vec<Observation>>, Outcome> {
    let rows = inventory_rows(actors)?;
    let expected = rows
        .iter()
        .map(|row| recorded_quantity(wram, row))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    let actual = rows
        .iter()
        .map(|row| Observation::quantity(row.field.label(), i64::from(row.value)))
        .collect();
    Ok(crate::replay::compare::ObservationLanes { expected, actual })
}

fn recorded_quantity(wram: &[u8], row: &InventoryRow) -> Result<Observation, Outcome> {
    let word = raw_word(wram, row.field.address(), "intro actor entry")?;
    Ok(Observation::quantity(row.field.label(), i64::from(word)))
}

fn setting_lanes(
    actors: &Actors,
    wram: &[u8],
) -> Result<[crate::replay::compare::ObservationLanes<Observation>; 2], Outcome> {
    let moonwalk = recorded_moonwalk(wram)?;
    let moonwalks = crate::replay::compare::ObservationLanes {
        expected: Observation::encoded("intro-actor.moonwalk", &moonwalk)?,
        actual: Observation::encoded("intro-actor.moonwalk", &actors.entry.settings.moonwalk)?,
    };
    let buttons = crate::replay::compare::ObservationLanes {
        expected: recorded_controls(wram, "intro-actor.buttons", 0x09b2)?,
        actual: played_controls("intro-actor.buttons", actors.buttons())?,
    };
    Ok([moonwalks, buttons])
}

fn played_active_actor(
    actors: &Actors,
    room: &intro_rooms::State<Box<projectiles::State>>,
) -> Result<Vec<Observation>, Outcome> {
    let quantity = Observation::quantity;
    let protection = quantity(
        "intro-actor.protection",
        i64::from(room.actor.health.protection.get()),
    );
    let push_hold = quantity(
        "intro-actor.push-hold",
        i64::from(room.actor.samus.movement.knockback.time_left.get()),
    );
    let view = actor_fields(
        &room.actor.samus.movement,
        &room.actor.samus.appearance,
        &room.actor.shots,
        ActorRoom {
            energy: room.actor.health.energy.whole,
            selection: room.actor.carry.selection,
            demo: room.actor.carry.demo,
            turns: room.actor.turns,
            missiles: actors.ammunition(Ammo::Missiles).count,
        },
    )?;
    let cannon_delay = quantity(
        "intro-actor.cannon-delay",
        i64::from(room.actor.samus.appearance.cannon.remaining()),
    );
    let kept = actors
        .players_map()
        .ok_or_else(|| data_failure(None, "intro actor without the player's kept map"))?;
    let saved = played_controls("intro-actor.saved-buttons", kept)?;
    Ok([protection, push_hold]
        .into_iter()
        .chain(view)
        .chain([cannon_delay, saved])
        .collect())
}

fn recorded_controls(wram: &[u8], name: &str, address: usize) -> Result<Observation, Outcome> {
    let words = wram
        .get(address..address.saturating_add(14))
        .ok_or_else(|| data_failure(None, "intro actor control words"))?;
    Ok(Observation {
        field: name.to_owned(),
        bytes: words.to_vec(),
    })
}

fn played_controls(
    name: &str,
    controls: &types::save_files::ControlBindings,
) -> Result<Observation, Outcome> {
    let words = game::exact::save_files::control_words(controls)
        .map_err(|button| super::unencodable(None, button))?;
    Ok(Observation {
        field: name.to_owned(),
        bytes: words.into_iter().flat_map(u16::to_le_bytes).collect(),
    })
}

pub(crate) fn fight_visibility(wram: &[u8]) -> Result<FightVisibility, Outcome> {
    if raw_word(wram, 0x1a57, "intro fight visibility")? == 0 {
        Ok(FightVisibility::Hidden)
    } else {
        Ok(FightVisibility::InFront)
    }
}

fn native_room_fields(
    wram: &[u8],
    native: intro_rooms::RoomStart,
    initial: Observation,
) -> Result<Vec<Observation>, Outcome> {
    let quantity = Observation::quantity;
    let width = word(wram, source::ROOM_BLOCK_WIDTH)?;
    let height = word(wram, source::ROOM_BLOCK_HEIGHT)?;
    let populated_rows = match native {
        intro_rooms::RoomStart::Discovery => 12,
        intro_rooms::RoomStart::Fight => 14,
    };
    let length = usize::from(width)
        .saturating_mul(populated_rows)
        .saturating_mul(2);
    let bytes = crate::source::LEVEL_DATA
        .read(wram)
        .ok()
        .and_then(|level| level.get(..length))
        .ok_or_else(|| data_failure(None, "intro room installed rectangle"))?;
    Ok(Vec::from([
        initial,
        quantity("intro-room.width", i64::from(width)),
        quantity("intro-room.height", i64::from(height)),
        Observation {
            field: "intro-room.populated".to_owned(),
            bytes: bytes.to_vec(),
        },
    ]))
}

fn played_room_fields(
    content: &intro_rooms::Content,
    active: intro_rooms::RoomStart,
    initial: Observation,
) -> Vec<Observation> {
    let quantity = Observation::quantity;
    let opened = content.opened.of(active);
    Vec::from([
        initial,
        quantity("intro-room.width", i64::from(opened.size.columns)),
        quantity("intro-room.height", i64::from(opened.size.rows)),
        Observation {
            field: "intro-room.populated".to_owned(),
            bytes: opened
                .cells
                .iter()
                .flat_map(|cell| cell::word(cell.kind, cell.look).to_le_bytes())
                .collect(),
        },
    ])
}

pub(crate) fn populated(
    room: Option<intro_rooms::RoomStart>,
    content: &intro_rooms::Content,
    wram: &[u8],
    native_room: Option<intro_rooms::RoomStart>,
) -> Result<crate::replay::compare::ObservationLanes<Vec<Observation>>, Outcome> {
    let visibility = |start: Option<intro_rooms::RoomStart>| match start {
        Some(_) => FightVisibility::InFront,
        None => FightVisibility::Hidden,
    };
    let initial_expected = Observation::encoded("intro-actor.shown", &visibility(native_room))?;
    let initial_actual = Observation::encoded("intro-actor.shown", &visibility(room))?;
    let expected = match native_room {
        Some(native) => native_room_fields(wram, native, initial_expected)?,
        None => Vec::from([initial_expected]),
    };
    let actual = match room {
        Some(active) => played_room_fields(content, active, initial_actual),
        None => Vec::from([initial_actual]),
    };
    Ok(crate::replay::compare::ObservationLanes { expected, actual })
}

const fn room_cut(record: &oracle_record::FrameRecord) -> scenes::cut::CutEnd {
    if is_finished(record) {
        scenes::cut::CutEnd::Finished
    } else {
        scenes::cut::CutEnd::Unfinished
    }
}
