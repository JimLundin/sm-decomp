use actors::clock::{ActorClock, Participation};
use actors::effect::{
    ActiveEffect, Burst, BurstKind, EffectClip, EffectClips, EffectShow, EffectSlots,
};
use actors::shaft::ActorDrawVisit;
use actors::shaft::overlay::OverlayFigure;
use actors::shaft::picture::{
    Displacement, DrawView, FigureId, FigureRequest, PreScrollView, RoomPoint, ScreenPoint,
};
use enum_map::enum_map;
use serde::{Deserialize, Serialize};
use types::program::{At, Cursor, Frames, StepIndex, Times, clip};

#[derive(Serialize, Deserialize)]
struct SavedPool {
    effects: EffectSlots,
}

#[test]
fn screen_displacement_wraps_each_coordinate_in_its_own_axis() {
    let edge = ScreenPoint {
        x: i16::MAX,
        y: i16::MIN,
    };
    let step = Displacement { dx: 1, dy: -1 };
    let opposite = ScreenPoint {
        x: i16::MIN,
        y: i16::MAX,
    };
    assert_eq!(edge + step, opposite);
    assert_eq!(opposite - step, edge);
    assert_eq!(opposite - edge, step);
    assert_eq!(edge - opposite, Displacement { dx: -1, dy: 1 });
    assert_eq!(
        edge + Displacement { dx: -2, dy: 3 },
        ScreenPoint {
            x: 32765,
            y: -32765
        }
    );
}

#[test]
fn screen_difference_keeps_direction_and_axis() {
    let origin = ScreenPoint { x: 17, y: -31 };
    let point = ScreenPoint { x: 3, y: 19 };
    let offset = Displacement { dx: -14, dy: 50 };
    assert_eq!(point - origin, offset);
    assert_eq!(point - offset, origin);
    assert_eq!(origin + offset, point);
}

#[test]
fn restored_clock_advances_and_spends_shake() {
    let original = ActorClock { count: 1, shake: 2 };
    let saved = toml::to_string(&original).unwrap();
    assert_eq!(saved, "count = 1\nshake = 2\n");
    let mut clock: ActorClock = toml::from_str(&saved).unwrap();
    assert_eq!(clock, original);

    let centre = RoomPoint { x: 10, y: 20 };
    clock.advance(Participation::Ran);
    let picture = ActorDrawVisit::schedule(
        Participation::Ran,
        Some(OverlayFigure {
            anchor: types::Pair {
                x: core::num::Wrapping(centre.x),
                y: core::num::Wrapping(centre.y),
            },
            figure: FigureId(1),
        }),
        0,
        PreScrollView(centre),
    )
    .map(|visit| visit.draw(&mut clock, DrawView(centre)));
    assert_eq!(
        picture.map(|request| request.origin),
        Some(ScreenPoint { x: -1, y: 0 })
    );
    assert_eq!(clock, ActorClock { count: 2, shake: 1 });
}

const fn on(step: usize, turns: Frames) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold: turns,
        counter: None,
    }
}

fn cursor_at(pool: &EffectSlots, slot: usize) -> Option<Cursor> {
    pool.places()
        .get(slot)
        .copied()
        .flatten()
        .map(|effect| effect.cursor)
}

#[test]
fn restored_effect_continues_at_its_stored_show() {
    let centre = RoomPoint { x: 10, y: 20 };
    let view = PreScrollView(centre);
    let clips = enum_map! {
        BurstKind::Smoke => EffectClip::showing(shown(1, Frames::ONE), &[]),
        BurstKind::SmallExplosion => EffectClip::showing(
            shown(1, Frames::ONE),
            &[shown(2, Frames::ONE)],
        ),
    };
    let mut original = EffectSlots::default();
    original.accept(&[Burst {
        kind: BurstKind::SmallExplosion,
        centre,
    }]);
    original.advance(view, &clips);
    original.advance(view, &clips);

    let smoke = Burst {
        kind: BurstKind::Smoke,
        centre,
    };
    original.accept(&std::iter::repeat_n(smoke, original.places().len()).collect::<Vec<Burst>>());
    let saved_pool = SavedPool { effects: original };
    let saved = toml::to_string(&saved_pool).unwrap();
    let SavedPool { effects } = toml::from_str(&saved).unwrap();
    let mut restored = effects;
    assert_eq!(
        Some(&restored).filter(|pool| pool.admitted_by(&clips)),
        Some(&restored)
    );
    assert_eq!(restored, saved_pool.effects);
    let last = restored.places().len() - 1;
    assert_eq!(cursor_at(&restored, last), Some(on(1, Frames::ONE)));
    restored.advance(view, &clips);
    assert_eq!(restored.places().last(), Some(&None));
    assert_eq!(cursor_at(&restored, 0), Some(on(0, Frames::ONE)));
}

const fn shown(figure: u16, hold: Frames) -> EffectShow {
    EffectShow {
        figure: FigureId(figure),
        hold,
    }
}

const SHOWING_SLOT: usize = 17;
const WAITING_SLOT: usize = 16;

fn mixed_clips() -> EffectClips {
    enum_map! {
        BurstKind::Smoke => EffectClip::showing(
            shown(1, Frames::of::<3>()),
            &[shown(2, Frames::of::<2>())],
        ),
        BurstKind::SmallExplosion => EffectClip::showing(shown(5, Frames::of::<4>()), &[]),
    }
}

fn mixed_pool(clips: &EffectClips, view: PreScrollView) -> EffectSlots {
    let mut pool = EffectSlots::default();
    pool.accept(&[Burst {
        kind: BurstKind::Smoke,
        centre: RoomPoint { x: 10, y: 20 },
    }]);
    pool.advance(view, clips);
    pool.advance(view, clips);
    pool.accept(&[Burst {
        kind: BurstKind::SmallExplosion,
        centre: RoomPoint { x: 200, y: 20 },
    }]);
    pool
}

#[derive(Serialize, Deserialize)]
struct SavedSlots {
    occupied: Vec<Occupied>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Occupied {
    slot: usize,
    effect: ActiveEffect,
}

impl Occupied {
    fn of(slot: usize, effect: Option<ActiveEffect>) -> Option<Self> {
        Some(Self {
            slot,
            effect: effect?,
        })
    }
}

impl SavedSlots {
    fn of(pool: &EffectSlots) -> Self {
        let occupied = pool.places().iter().copied().enumerate();
        Self {
            occupied: occupied
                .filter_map(|(slot, effect)| Occupied::of(slot, effect))
                .collect(),
        }
    }

    fn pool(&self) -> EffectSlots {
        let places = core::array::from_fn(|index| {
            self.occupied
                .iter()
                .rfind(|occupied| occupied.slot == index)
                .map(|occupied| occupied.effect)
        });
        EffectSlots::from(places)
    }
}

#[derive(PartialEq, Eq)]
struct Turn {
    pool: EffectSlots,
    drawn: Vec<FigureRequest>,
}

impl core::fmt::Debug for Turn {
    fn fmt(&self, out: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        out.debug_tuple("")
            .field(&self.pool)
            .field(&self.drawn)
            .finish()
    }
}

fn continuation(mut pool: EffectSlots, clips: &EffectClips) -> Vec<Turn> {
    [0, 0, 100, 100, 100, 100]
        .into_iter()
        .map(|x| advance_turn(&mut pool, x, clips))
        .collect()
}

fn advance_turn(pool: &mut EffectSlots, x: u16, clips: &EffectClips) -> Turn {
    let view = RoomPoint { x, y: 0 };
    pool.advance(PreScrollView(view), clips);
    let drawn = pool
        .pictures(DrawView(view), Displacement { dx: 0, dy: 0 }, clips)
        .collect();
    Turn {
        pool: pool.clone(),
        drawn,
    }
}

fn admitted_cursors(pool: &EffectSlots, clips: &EffectClips, cursors: &[Cursor]) -> Vec<Cursor> {
    cursors
        .iter()
        .copied()
        .filter(|&cursor| with_cursor(pool, SHOWING_SLOT, cursor).admitted_by(clips))
        .collect()
}

const fn figure_number(request: FigureRequest) -> u16 {
    let FigureId(figure) = request.figure;
    figure
}

fn with_cursor(pool: &EffectSlots, slot: usize, cursor: Cursor) -> EffectSlots {
    let &(mut places) = pool.places();
    if let Some(Some(effect)) = places.get_mut(slot) {
        effect.cursor = cursor;
    }
    EffectSlots::from(places)
}

#[test]
fn mixed_slot_admission_witness() {
    let clips = mixed_clips();
    let original = mixed_pool(&clips, PreScrollView(RoomPoint { x: 0, y: 0 }));
    assert_eq!(
        cursor_at(&original, SHOWING_SLOT),
        Some(on(0, Frames::of::<2>()))
    );
    assert_eq!(cursor_at(&original, WAITING_SLOT), Some(clip::START));
    assert_eq!(
        original
            .places()
            .iter()
            .filter(|slot| slot.is_none())
            .count(),
        16
    );

    let saved = toml::to_string(&SavedSlots::of(&original)).unwrap();
    let decoded: SavedSlots = toml::from_str(&saved).unwrap();
    let restored = decoded.pool();
    assert_eq!(
        Some(&restored).filter(|pool| pool.admitted_by(&clips)),
        Some(&restored)
    );
    assert_eq!(restored, original);
    let uninterrupted = continuation(original.clone(), &clips);
    assert_eq!(continuation(restored, &clips), uninterrupted);
    let figures: Vec<Vec<u16>> = uninterrupted
        .iter()
        .map(|turn| turn.drawn.iter().copied().map(figure_number).collect())
        .collect();
    assert_eq!(
        figures,
        [vec![1, 5], vec![2, 5], vec![5], vec![5], vec![], vec![]]
    );

    check_cursor_admission(&original, &clips);
}

fn check_cursor_admission(original: &EffectSlots, clips: &EffectClips) {
    let counted = |cursor: Cursor| Cursor {
        counter: Times::new(2),
        ..cursor
    };
    let malformed = [
        Cursor {
            at: At::Before(StepIndex(1)),
            ..clip::START
        },
        Cursor {
            hold: Frames::of::<2>(),
            ..clip::START
        },
        on(0, Frames::of::<4>()),
        on(1, Frames::of::<3>()),
        on(2, Frames::ONE),
        on(3, Frames::ONE),
        counted(clip::START),
        counted(on(0, Frames::ONE)),
    ];
    assert_eq!(admitted_cursors(original, clips, &malformed), []);
    let accepted = [
        clip::START,
        on(0, Frames::of::<3>()),
        on(1, Frames::of::<2>()),
        on(1, Frames::ONE),
    ];
    assert_eq!(admitted_cursors(original, clips, &accepted), accepted);
}

#[test]
fn a_cursor_hold_is_required_and_positive() {
    let saved = toml::to_string(&on(0, Frames::of::<2>())).unwrap();
    assert_ne!(saved.find("hold = 2"), None);
    assert_eq!(
        toml::from_str::<Cursor>(&saved).unwrap(),
        on(0, Frames::of::<2>())
    );
    assert_eq!(
        toml::from_str::<Cursor>(&saved.replace("hold = 2", "hold = 0")).ok(),
        None
    );
    assert_eq!(
        toml::from_str::<Cursor>(&saved.replace("hold = 2", "")).ok(),
        None
    );
}
