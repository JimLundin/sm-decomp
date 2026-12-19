use super::word;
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

const SLOT_HEADER: usize = 0x1997;
const SLOT_X: usize = 0x1a4b;
const SLOT_Y: usize = 0x1a93;
const SLOT_CURSOR: usize = 0x1b47;
const SLOT_MAP: usize = 0x1b6b;
const SLOT_TIMER: usize = 0x1b8f;
const DUST_OR_EXPLOSION: u16 = 0xe509;
const NO_MAP: u16 = 0x8000;

pub(crate) fn expected(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    (0..18)
        .map(|index| decode_slot(record, index).map(|slot| observation(index, slot)))
        .collect()
}

type ObservedEffect = (Burst, Option<(usize, u16)>);

fn decode_slot(record: &FrameRecord, index: usize) -> Result<Option<ObservedEffect>, Outcome> {
    let read = |field: usize| word(record, field.saturating_add(index.saturating_mul(2)));
    let bad = || data_failure(Some(record.index), "shaft effect slot");
    match read(SLOT_HEADER)? {
        0 => return Ok(None),
        DUST_OR_EXPLOSION => (),
        _ => return Err(bad()),
    }
    let cursor = read(SLOT_CURSOR)?;
    let (kind, first) = match cursor {
        0xe138..=0xe150 => (BurstKind::SmallExplosion, 0xe138),
        0xe1ea..=0xe1fa => (BurstKind::Smoke, 0xe1ea),
        _ => return Err(bad()),
    };
    let offset = cursor.saturating_sub(first);
    let map_pending = read(SLOT_MAP)? == NO_MAP;
    let remaining = NonZeroU16::new(read(SLOT_TIMER)?).ok_or_else(bad)?;
    let shown = match (offset, map_pending) {
        (0, true) if remaining == NonZeroU16::MIN => None,
        (offset, false) if offset.is_multiple_of(4) => Some((
            usize::from(offset / 4).checked_sub(1).ok_or_else(bad)?,
            remaining.get(),
        )),
        _ => return Err(bad()),
    };
    Ok(Some((
        Burst {
            kind,
            centre: RoomPoint {
                x: read(SLOT_X)?,
                y: read(SLOT_Y)?,
            },
        },
        shown,
    )))
}

fn observation(index: usize, effect: Option<ObservedEffect>) -> Observation {
    let mut bytes = Vec::new();
    if let Some((burst, shown)) = effect {
        bytes.push(match burst.kind {
            BurstKind::Smoke => 0,
            BurstKind::SmallExplosion => 1,
        });
        bytes.extend(burst.centre.x.to_le_bytes());
        bytes.extend(burst.centre.y.to_le_bytes());
        if let Some((frame, remaining)) = shown {
            bytes.extend(u16::try_from(frame).unwrap_or(u16::MAX).to_le_bytes());
            bytes.extend(remaining.to_le_bytes());
        }
    }
    Observation {
        field: format!("shaft-effects.slot-{index}"),
        bytes,
    }
}

pub(crate) fn actual(pool: &EffectSlots) -> impl Iterator<Item = Observation> + '_ {
    let places = pool.places();
    places.iter().copied().enumerate().map(|(index, effect)| {
        let projected = effect.map(|effect| {
            let shown = match effect.cursor.at {
                At::Before(_) => None,
                At::On(StepIndex(frame)) => Some((frame, effect.cursor.hold.get())),
            };
            (effect.burst, shown)
        });
        observation(index, projected)
    })
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn live_bursts_restore_pending_fade_and_ordinary_room_effects() -> Result<(), Outcome> {
    use super::super::{
        Run, appearance, movement, open_rows, ordinary, read_lock, seed_controller, tests,
    };
    use super::HALL;
    use crate::replay::compare::compare;

    let sources = tests::sources();
    let lock = read_lock(&sources)?;
    let mut rows = open_rows(&sources, &lock, HALL)?;
    let mut previous = rows.record(0)?;
    let mut controller = seed_controller(&previous)?;
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed()?;
    let mut run = Run::from_record(&previous, &content, &witnesses)?;
    let mut restored = Vec::new();
    let mut slot_checks = 0_usize;
    for cut in 1..=518 {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        let fields = run.step(&super::super::rows::Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        })?;
        slot_checks = slot_checks.saturating_add(
            fields
                .iter()
                .filter(|field| field.field.starts_with("shaft-effects.slot-"))
                .count(),
        );
        for continuation in &mut restored {
            let resumed: &mut Run<'_> = continuation;
            let replayed = resumed.step(&super::super::rows::Turn {
                controller,
                previous: &previous,
                current: &current,
                cut,
                place: (&row, local),
            })?;
            assert!(
                compare(&fields, &replayed).is_ok(),
                "restored effect observations at {cut}"
            );
            assert!(
                run.view()?.state.station.escape_shaft
                    == resumed.view()?.state.station.escape_shaft,
                "restored shaft owners at {cut}"
            );
            assert!(
                run.view()?.video == resumed.view()?.video,
                "restored pending and published video at {cut}"
            );
        }
        if matches!(cut, 241 | 285) {
            restored.push(restore_effects(&run, cut));
        }
        controller = controller.read(&current);
        previous = current;
    }
    assert_eq!(slot_checks, 5292);
    Ok(())
}

#[cfg(test)]
fn restore_effects<'a>(run: &super::super::Run<'a>, cut: u64) -> super::super::Run<'a> {
    use data::{
        assets::room_effects::{Picture, ShaftBurst},
        spritemap::Spritemap,
    };
    use game::production::played::{Fault, shaft::BurstArt};

    let shaft = run
        .view()
        .unwrap()
        .state
        .station
        .escape_shaft
        .as_ref()
        .unwrap();
    assert!(
        shaft.effects.slots().places().iter().any(Option::is_some),
        "occupied checkpoint at {cut}"
    );
    let bytes = canonical::try_to_bytes(&shaft.effects).unwrap();
    let mut snapshot = game::production::RoomAdmission::into_room(run.production.clone()).unwrap();
    snapshot
        .0
        .station
        .escape_shaft
        .as_mut()
        .unwrap()
        .vents
        .pop()
        .unwrap();
    assert!(matches!(
        run.played.admit(snapshot),
        Err(game::production::AdmissionFault::Played(Fault::Actor(
            ActorFault::STATION_STATE
        )))
    ));
    let mut continuation = run.restore_room(cut).unwrap();
    continuation.edit_room(|(state, room, ..)| {
        let restored = state.station.escape_shaft.as_mut().unwrap();
        restored.effects = game::production::played::shaft::ShaftEffects::default();
        let picture = || Picture {
            hold: NonZeroU16::MIN,
            sprites: Spritemap::default(),
        };
        let foreign = BurstArt::new(ShaftBurst {
            smoke: core::array::from_fn(|_| picture()),
            small_explosion: core::array::from_fn(|_| picture()),
        })
        .unwrap();
        for rejected in [None, Some(&foreign)] {
            assert_eq!(
                restored.restore_effects(&bytes, rejected),
                Err(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))
            );
            let slots = restored.effects.slots();
            assert!(slots.places().iter().all(Option::is_none));
        }
        restored
            .restore_effects(&bytes, run.played.shaft_burst_art.as_ref())
            .unwrap();
        assert_eq!(restored.effects, shaft.effects, "restored pool at {cut}");
        let video = &mut room.video;
        *video = canonical::from_bytes(&canonical::try_to_bytes(video).unwrap()).unwrap();
        if cut == 241 {
            assert!(
                video.batch.sprites.0 != 0,
                "effect picture still waiting for publication"
            );
        }
    });
    continuation
}
