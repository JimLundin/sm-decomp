use super::{EFFECT_SLOTS, EffectHeader};
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use actors::{
    effect::{Burst, BurstKind, EffectSlots},
    shaft::picture::RoomPoint,
};
use core::num::NonZeroU16;
#[cfg(test)]
use game::production::played::station::ActorFault;
use oracle_record::FrameRecord;
use types::program::{At, StepIndex};

const NO_MAP: u16 = 0x8000;

pub(crate) fn expected(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    (0..EFFECT_SLOTS.count)
        .map(|index| observation(index, decode_slot(record, index)?.as_ref()))
        .collect()
}

#[derive(serde::Serialize)]
struct ObservedEffect {
    burst: Burst,
    shown: Option<ShownFrame>,
}

impl ObservedEffect {
    const fn from_live(current: actors::effect::ActiveEffect) -> Self {
        let shown = match current.cursor.at {
            At::Before(_) => None,
            At::On(StepIndex(frame)) => Some(ShownFrame {
                index: frame,
                remaining: current.cursor.hold.get(),
            }),
        };
        Self {
            burst: current.burst,
            shown,
        }
    }
}

#[derive(serde::Serialize)]
struct ShownFrame {
    index: usize,
    remaining: u16,
}

enum MapState {
    Pending,
    Mapped,
}

fn decode_slot(record: &FrameRecord, index: usize) -> Result<Option<ObservedEffect>, Outcome> {
    match EFFECT_SLOTS.header(record, index)? {
        EffectHeader::Vacant => Ok(None),
        EffectHeader::Burst => decode_burst(record, index),
        EffectHeader::Foreign => Err(data_failure(Some(record.index), "shaft effect slot")),
    }
}

fn decode_burst(record: &FrameRecord, index: usize) -> Result<Option<ObservedEffect>, Outcome> {
    let read = |field| EFFECT_SLOTS.read(record, index, field);
    let bad = || data_failure(Some(record.index), "shaft effect slot");
    let cursor = read(EFFECT_SLOTS.cursor)?;
    let kind = match cursor {
        0xe138..=0xe150 => Ok(BurstKind::SmallExplosion),
        0xe1ea..=0xe1fa => Ok(BurstKind::Smoke),
        _ => Err(bad()),
    }?;
    let offset = cursor.saturating_sub(first_cursor(kind));
    let map = match read(EFFECT_SLOTS.map)? {
        NO_MAP => MapState::Pending,
        _ => MapState::Mapped,
    };
    let remaining = NonZeroU16::new(read(EFFECT_SLOTS.timer)?).ok_or_else(bad)?;
    let shown = match (offset, map, remaining.get()) {
        (0, MapState::Pending, 1) => Ok(None),
        (aligned, MapState::Mapped, left) if aligned % 4 == 0 => Ok(Some(ShownFrame {
            index: usize::from(aligned / 4).checked_sub(1).ok_or_else(bad)?,
            remaining: left,
        })),
        _ => Err(bad()),
    }?;
    Ok(Some(ObservedEffect {
        burst: Burst {
            kind,
            centre: RoomPoint {
                x: read(EFFECT_SLOTS.x)?,
                y: read(EFFECT_SLOTS.y)?,
            },
        },
        shown,
    }))
}

const fn first_cursor(kind: BurstKind) -> u16 {
    match kind {
        BurstKind::SmallExplosion => 0xe138,
        BurstKind::Smoke => 0xe1ea,
    }
}

fn observation(index: usize, effect: Option<&ObservedEffect>) -> Result<Observation, Outcome> {
    Observation::encoded(&format!("shaft-effects.slot-{index}"), &effect)
}

pub(crate) fn actual(pool: &EffectSlots) -> Result<Vec<Observation>, Outcome> {
    pool.places()
        .iter()
        .copied()
        .enumerate()
        .map(|(index, effect)| observation(index, effect.map(ObservedEffect::from_live).as_ref()))
        .collect()
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn live_bursts_restore_pending_fade_and_ordinary_room_effects() -> Result<(), Outcome> {
    use super::super::{Run, open_rows, ordinary, read_lock, seed_controller, tests};
    use super::HALL;

    let sources = tests::sources();
    let lock = read_lock(&sources)?;
    let mut rows = open_rows(&sources, &lock, HALL)?;
    let previous = rows.record(0)?;
    let controller = seed_controller(&previous)?;
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed()?;
    let mut run = Run::from_record(&previous, &content, &witnesses)?;
    let mut restored = Vec::new();
    let mut slot_checks = 0_usize;
    let mut cursor = super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=518 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = cursor.turn(current, cut, place);
        let fields = run.step(&turn)?;
        slot_checks = slot_checks.saturating_add(effect_slot_fields(&fields));
        check_continuations(&mut restored, &run, &turn, &fields)?;
        if matches!(cut, 241 | 285) {
            restored.push(run.with_restored_effects(cut));
        }
        cursor.finish(turn.current);
    }
    assert_eq!(slot_checks, 5292);
    Ok(())
}

#[cfg(test)]
fn effect_slot_fields(fields: &[Observation]) -> usize {
    fields
        .iter()
        .filter(|field| field.field.starts_with("shaft-effects.slot-"))
        .count()
}

#[cfg(test)]
fn check_continuations(
    restored: &mut [super::super::Run],
    run: &super::super::Run,
    turn: &super::super::rows::Turn,
    fields: &[Observation],
) -> Result<(), Outcome> {
    let cut = turn.cut;
    for resumed in restored {
        let replayed = resumed.step(turn)?;
        assert_eq!(
            crate::replay::compare::compare(fields, &replayed).err(),
            None,
            "restored effect observations at {cut}"
        );
        assert!(
            run.view()?.state.station == resumed.view()?.state.station,
            "restored shaft owners at {cut}"
        );
        assert!(
            run.view()?.video == resumed.view()?.video,
            "restored pending and published video at {cut}"
        );
    }
    Ok(())
}

#[cfg(test)]
impl super::super::Run<'_> {
    fn with_restored_effects(&self, cut: u64) -> Self {
        let shaft = self
            .view()
            .unwrap()
            .state
            .station
            .escape_shaft
            .as_ref()
            .unwrap();
        let restore = PoolRestore {
            bytes: checkpoint_bytes(self, shaft, cut),
            shaft,
            cut,
        };
        let mut continuation = self.restore_room(cut).unwrap();
        continuation.edit_room(|snapshot| self.restore_pool(snapshot, &restore));
        continuation
    }

    fn restore_pool(
        &self,
        game::production::RoomSnapshot {
            room: state,
            video: room,
            ..
        }: &mut game::production::RoomSnapshot,
        PoolRestore { bytes, shaft, cut }: &PoolRestore<'_>,
    ) {
        let restored = state.station.escape_shaft.as_mut().unwrap();
        check_rejected_restores(restored, bytes);
        restored
            .restore_effects(bytes, self.played.content().shaft_burst_art.as_ref())
            .unwrap();
        assert!(restored.effects == shaft.effects, "restored pool at {cut}");
        reload_video(&mut room.video, *cut);
    }
}

#[cfg(test)]
mod restore {
    pub(super) struct PoolRestore<'shaft> {
        pub(super) bytes: canonical::CheckpointBytes,
        pub(super) shaft: &'shaft game::production::played::shaft::EscapeShaft,
        pub(super) cut: u64,
    }
}
#[cfg(test)]
use restore::PoolRestore;

#[cfg(test)]
fn reload_video(video: &mut game::state::video::Video, cut: u64) {
    *video = canonical::from_bytes(&canonical::try_to_bytes(video).unwrap()).unwrap();
    if cut == 241 {
        assert_ne!(
            video.batch.sprites.count(),
            0,
            "effect picture still waiting for publication"
        );
    }
}

#[cfg(test)]
fn checkpoint_bytes(
    run: &super::super::Run,
    shaft: &game::production::played::shaft::EscapeShaft,
    cut: u64,
) -> canonical::CheckpointBytes {
    use game::production::played::Fault;

    assert_ne!(
        shaft
            .effects
            .slots()
            .places()
            .iter()
            .position(Option::is_some),
        None,
        "occupied checkpoint at {cut}"
    );
    let bytes = canonical::try_to_bytes(&shaft.effects).unwrap();
    let mut snapshot = game::production::RoomAdmission::into_room(run.production.clone()).unwrap();
    snapshot.room.station.actors.leave();
    assert_eq!(
        run.played.admit(snapshot).err(),
        Some(game::production::AdmissionFault::Played(Fault::Actor(
            ActorFault::STATION_STATE
        )))
    );
    bytes
}

#[cfg(test)]
fn check_rejected_restores(
    restored: &mut game::production::played::shaft::EscapeShaft,
    bytes: &canonical::CheckpointBytes,
) {
    use data::{
        assets::room_effects::{Picture, ShaftBurst},
        spritemap::Spritemap,
    };
    use game::production::played::{Fault, shaft::BurstArt};

    fn vacant_effect_slot(_: usize) -> Picture {
        Picture {
            hold: NonZeroU16::MIN,
            sprites: Spritemap::default(),
        }
    }
    restored.clear_effects();
    let foreign = BurstArt::new(ShaftBurst {
        smoke: core::array::from_fn(vacant_effect_slot),
        small_explosion: core::array::from_fn(vacant_effect_slot),
    })
    .unwrap();
    for rejected in [None, Some(&foreign)] {
        assert_eq!(
            restored.restore_effects(bytes, rejected),
            Err(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))
        );
        let slots = restored.effects.slots();
        assert_eq!(slots.places().iter().position(Option::is_some), None);
    }
}
