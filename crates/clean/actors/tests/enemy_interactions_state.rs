use actors::actor::{ActorClock, ActorDrawVisit, Participation, ShaftActor};
use actors::ceres::picture::{
    Displacement, DrawView, EffectSlot, FigureId, FigureRequest, PreScrollView, RoomPoint,
    ScreenPoint,
};
use actors::effect::{
    ActiveEffect, Burst, BurstKind, EffectClip, EffectClips, EffectSlots, InadmissibleEffect,
    WAITING,
};
use enum_map::enum_map;
use serde::{Deserialize, Serialize};
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times};

#[derive(Serialize, Deserialize)]
struct SavedPool {
    effects: EffectSlots,
}

#[test]
fn restored_clock_advances_and_spends_shake() -> Result<(), Box<dyn std::error::Error>> {
    let original = ActorClock { count: 1, shake: 2 };
    let saved = toml::to_string(&original)?;
    assert_eq!(saved, "count = 1\nshake = 2\n");
    let mut clock: ActorClock = toml::from_str(&saved)?;
    assert_eq!(clock, original);

    let centre = RoomPoint { x: 10, y: 20 };
    clock.advance(Participation::Ran);
    let picture = ActorDrawVisit::schedule(
        Participation::Ran,
        Some((ShaftActor::Overlay { centre, radius: 0 }, FigureId(1))),
        PreScrollView(centre),
    )
    .and_then(|visit| visit.draw(&mut clock, DrawView(centre)));
    assert_eq!(
        picture.map(|request| request.origin),
        Some(ScreenPoint { x: -1, y: 0 })
    );
    assert_eq!(clock, ActorClock { count: 2, shake: 1 });
    Ok(())
}

const fn on(step: usize, turns: Frames) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold: turns,
        counter: None,
    }
}

fn cursor_at(pool: &EffectSlots, slot: usize) -> Option<Cursor> {
    pool.0
        .get(slot)
        .copied()
        .flatten()
        .map(|effect| effect.cursor)
}

#[test]
fn restored_effect_continues_at_its_stored_show() -> Result<(), Box<dyn std::error::Error>> {
    let centre = RoomPoint { x: 10, y: 20 };
    let view = PreScrollView(centre);
    let clips = enum_map! {
        BurstKind::Smoke => EffectClip::showing((FigureId(1), Frames::ONE), []),
        BurstKind::SmallExplosion => EffectClip::showing(
            (FigureId(1), Frames::ONE),
            [(FigureId(2), Frames::ONE)],
        ),
    };
    let mut original = EffectSlots::default();
    original.accept([Burst {
        kind: BurstKind::SmallExplosion,
        centre,
    }]);
    original.advance(view, &clips);
    original.advance(view, &clips);

    let smoke = Burst {
        kind: BurstKind::Smoke,
        centre,
    };
    original.accept(std::iter::repeat_n(smoke, original.0.len()));
    let saved_pool = SavedPool { effects: original };
    let saved = toml::to_string(&saved_pool)?;
    let SavedPool { effects } = toml::from_str(&saved)?;
    let mut restored = EffectSlots::restore(effects, &clips)?;
    assert_eq!(restored, saved_pool.effects);
    let last = restored.0.len() - 1;
    assert_eq!(cursor_at(&restored, last), Some(on(1, Frames::ONE)));
    restored.advance(view, &clips);
    assert_eq!(restored.0.last(), Some(&None));
    assert_eq!(cursor_at(&restored, 0), Some(on(0, Frames::ONE)));
    Ok(())
}

const SHOWING_SLOT: usize = 17;
const WAITING_SLOT: usize = 16;

/// Smoke shows figure 1 for three turns and figure 2 for two, then ends at step 2. A small
/// explosion shows figure 5 for four turns.
fn mixed_clips() -> EffectClips {
    enum_map! {
        BurstKind::Smoke => EffectClip::showing(
            (FigureId(1), Frames::of::<3>()),
            [(FigureId(2), Frames::of::<2>())],
        ),
        BurstKind::SmallExplosion => EffectClip::showing((FigureId(5), Frames::of::<4>()), []),
    }
}

/// Plays smoke in slot 17 for two turns, then accepts a small explosion into slot 16: the pool
/// holds a showing, a waiting and sixteen empty slots.
fn mixed_pool(clips: &EffectClips, view: PreScrollView) -> EffectSlots {
    let mut pool = EffectSlots::default();
    pool.accept([Burst {
        kind: BurstKind::Smoke,
        centre: RoomPoint { x: 10, y: 20 },
    }]);
    pool.advance(view, clips);
    pool.advance(view, clips);
    pool.accept([Burst {
        kind: BurstKind::SmallExplosion,
        centre: RoomPoint { x: 200, y: 20 },
    }]);
    pool
}

/// A save that lists occupied slots only, since an empty slot retains nothing.
#[derive(Serialize, Deserialize)]
struct SavedSlots {
    occupied: Vec<(usize, ActiveEffect)>,
}

impl SavedSlots {
    fn of(pool: &EffectSlots) -> Self {
        let occupied = pool.0.iter().enumerate();
        Self {
            occupied: occupied
                .filter_map(|(slot, effect)| Some((slot, (*effect)?)))
                .collect(),
        }
    }

    fn pool(&self) -> EffectSlots {
        let mut pool = EffectSlots::default();
        for &(slot, effect) in &self.occupied {
            if let Some(place) = pool.0.get_mut(slot) {
                *place = Some(effect);
            }
        }
        pool
    }
}

type Turn = (EffectSlots, Vec<FigureRequest>);

/// Each turn's advance and drawing. The view moves on the third turn, so slot 17 leaves its
/// lifetime window while it still shows its second figure.
fn continuation(mut pool: EffectSlots, clips: &EffectClips) -> Vec<Turn> {
    [0, 0, 100, 100, 100, 100]
        .into_iter()
        .map(|x| {
            let view = RoomPoint { x, y: 0 };
            pool.advance(PreScrollView(view), clips);
            let drawn = pool
                .pictures(DrawView(view), Displacement { dx: 0, dy: 0 }, clips)
                .collect();
            (pool.clone(), drawn)
        })
        .collect()
}

fn with_cursor(pool: &EffectSlots, slot: usize, cursor: Cursor) -> EffectSlots {
    let mut pool = pool.clone();
    if let Some(Some(effect)) = pool.0.get_mut(slot) {
        *effect = ActiveEffect { cursor, ..*effect };
    }
    pool
}

#[test]
fn mixed_slot_admission_witness() -> Result<(), Box<dyn std::error::Error>> {
    let clips = mixed_clips();
    let original = mixed_pool(&clips, PreScrollView(RoomPoint { x: 0, y: 0 }));
    assert_eq!(
        cursor_at(&original, SHOWING_SLOT),
        Some(on(0, Frames::of::<2>()))
    );
    assert_eq!(cursor_at(&original, WAITING_SLOT), Some(WAITING));
    assert_eq!(original.0.iter().filter(|slot| slot.is_none()).count(), 16);

    let saved = toml::to_string(&SavedSlots::of(&original))?;
    let decoded: SavedSlots = toml::from_str(&saved)?;
    let restored = EffectSlots::restore(decoded.pool(), &clips)?;
    assert_eq!(restored, original);
    let uninterrupted = continuation(original.clone(), &clips);
    assert_eq!(continuation(restored, &clips), uninterrupted);
    let figures: Vec<Vec<u16>> = uninterrupted
        .iter()
        .map(|(_, drawn)| drawn.iter().map(|request| request.figure.0).collect())
        .collect();
    assert_eq!(
        figures,
        [vec![1, 5], vec![2, 5], vec![5], vec![5], vec![], vec![]]
    );

    let counted = |cursor: Cursor| Cursor {
        counter: Times::new(2),
        ..cursor
    };
    let malformed = [
        Cursor {
            at: At::Before(StepIndex(1)),
            ..WAITING
        },
        Cursor {
            hold: Frames::of::<2>(),
            ..WAITING
        },
        on(0, Frames::of::<4>()),
        on(1, Frames::of::<3>()),
        on(2, Frames::ONE),
        on(3, Frames::ONE),
        counted(WAITING),
        counted(on(0, Frames::ONE)),
    ];
    let refused = EffectSlot::new(SHOWING_SLOT).expect("a pool slot");
    for cursor in malformed {
        assert_eq!(
            EffectSlots::restore(with_cursor(&original, SHOWING_SLOT, cursor), &clips),
            Err(InadmissibleEffect { slot: refused }),
            "{cursor:?}"
        );
    }
    for cursor in [
        WAITING,
        on(0, Frames::of::<3>()),
        on(1, Frames::of::<2>()),
        on(1, Frames::ONE),
    ] {
        let pool = with_cursor(&original, SHOWING_SLOT, cursor);
        assert!(EffectSlots::restore(pool, &clips).is_ok(), "{cursor:?}");
    }
    Ok(())
}

#[test]
fn a_cursor_hold_is_required_and_positive() -> Result<(), Box<dyn std::error::Error>> {
    let saved = toml::to_string(&on(0, Frames::of::<2>()))?;
    assert!(saved.contains("hold = 2"));
    assert_eq!(toml::from_str::<Cursor>(&saved)?, on(0, Frames::of::<2>()));
    assert!(toml::from_str::<Cursor>(&saved.replace("hold = 2", "hold = 0")).is_err());
    assert!(toml::from_str::<Cursor>(&saved.replace("hold = 2", "")).is_err());
    Ok(())
}

#[test]
fn a_mounted_clip_is_one_or_more_shows_then_end() {
    let show = Step::Show {
        shows: FigureId(3),
        hold: Frames::of::<2>(),
    };
    let mounted = EffectClip::new(Program(vec![show.clone(), Step::End]));
    assert_eq!(
        mounted,
        Some(EffectClip::showing((FigureId(3), Frames::of::<2>()), []))
    );
    assert_eq!(EffectClip::new(Program(vec![Step::End])), None);
    assert_eq!(EffectClip::new(Program(vec![show.clone()])), None);
    let looping = Program(vec![show, Step::Goto(StepIndex(0)), Step::End]);
    assert_eq!(EffectClip::new(looping), None);
}
