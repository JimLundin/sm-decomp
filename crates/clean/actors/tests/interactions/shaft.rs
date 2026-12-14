use actors::actor::{ActorClock, ActorDrawVisit, Participation, ShaftActor};
use actors::ceres::ActorPosition;
use actors::ceres::picture::{
    BodyChoice, Displacement, DrawView, ElevatorAtStart, FigureId, FigureRequest, PreScrollView,
    RoomPoint, ScreenPoint, ShaftContribution, ShaftPicture, ShaftPictureOpportunity,
    ShaftPictureOrder, ShaftRoute,
};
use actors::effect::{
    ActiveEffect, Burst, BurstKind, EffectClip, EffectClips, EffectSlots, WAITING,
};
use enum_map::enum_map;
use serde::Deserialize;
use types::program::{At, Cursor, Frames, StepIndex};

use crate::{Entry, Source, flag::RecordedFlag};

type Picture = (u16, i16, i16);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vector {
    id: String,
    source: Source,
    pub(crate) entries: Vec<Entry>,
    observation: Option<String>,
    actor: Option<Clock>,
    #[serde(default)]
    vents: Vec<Vent>,
    overlay_actor: Option<OverlayActor>,
    #[serde(default)]
    refresh: RecordedFlag,
    lifetime_view: Option<[u16; 2]>,
    draw_view: Option<[u16; 2]>,
    effect_shake: Option<[i16; 2]>,
    #[serde(default)]
    clips: Clips,
    all_slots: Option<SavedEffect>,
    #[serde(default)]
    effects: Vec<OccupiedSlot>,
    #[serde(default)]
    bursts: Vec<Arrival>,
    overlay: Option<Picture>,
    samus: Option<Picture>,
    after: After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    actor: Option<Clock>,
    effects: Option<Vec<OccupiedSlot>>,
    draw: Option<Vec<Picture>>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Clock {
    count: u16,
    shake: u16,
}

impl From<Clock> for ActorClock {
    fn from(clock: Clock) -> Self {
        Self {
            count: clock.count,
            shake: clock.shake,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vent {
    position: usize,
    ran: RecordedFlag,
    figure: Option<u16>,
    mount: Option<[u16; 2]>,
    offset: Option<[i16; 2]>,
}

impl Vent {
    fn shown(&self) -> Option<(ShaftActor, FigureId)> {
        Some((
            ShaftActor::Vent {
                position: ActorPosition(self.position),
                mount: point(self.mount?),
                offset: displacement(self.offset?),
            },
            FigureId(self.figure?),
        ))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverlayActor {
    ran: RecordedFlag,
    figure: u16,
    centre: [u16; 2],
    radius: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum EffectKind {
    Smoke,
    SmallExplosion,
}

impl From<EffectKind> for BurstKind {
    fn from(kind: EffectKind) -> Self {
        match kind {
            EffectKind::Smoke => Self::Smoke,
            EffectKind::SmallExplosion => Self::SmallExplosion,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Arrival {
    kind: EffectKind,
    centre: [u16; 2],
}

impl From<Arrival> for Burst {
    fn from(arrival: Arrival) -> Self {
        Self {
            kind: arrival.kind.into(),
            centre: point(arrival.centre),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedEffect {
    kind: EffectKind,
    centre: [u16; 2],
    frame: Option<usize>,
    remaining: Option<Frames>,
}

impl SavedEffect {
    /// The vector's position is the clip's show index; a slot with no frame waits.
    fn effect(self) -> ActiveEffect {
        assert_eq!(self.frame.is_some(), self.remaining.is_some());
        let cursor = self
            .frame
            .zip(self.remaining)
            .map_or(WAITING, |(frame, hold)| Cursor {
                at: At::On(StepIndex(frame)),
                hold,
                counter: None,
            });
        ActiveEffect {
            burst: Arrival {
                kind: self.kind,
                centre: self.centre,
            }
            .into(),
            cursor,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct OccupiedSlot {
    slot: usize,
    kind: EffectKind,
    centre: [u16; 2],
    frame: Option<usize>,
    remaining: Option<Frames>,
}

type ProjectedSlot = (usize, BurstKind, RoomPoint, Option<usize>, Option<Frames>);

/// Projects each occupied slot's cursor onto the vector's show position and remaining hold.
fn projected(pool: &EffectSlots) -> Vec<ProjectedSlot> {
    pool.0
        .iter()
        .enumerate()
        .filter_map(|(slot, effect)| {
            let effect = (*effect)?;
            let shown = match effect.cursor.at {
                At::Before(_) => None,
                At::On(step) => Some((step.0, effect.cursor.hold)),
            };
            Some((
                slot,
                effect.burst.kind,
                effect.burst.centre,
                shown.map(|(frame, _)| frame),
                shown.map(|(_, hold)| hold),
            ))
        })
        .collect()
}

fn expected_slots(rows: &[OccupiedSlot]) -> Vec<ProjectedSlot> {
    let mut rows: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.slot,
                row.kind.into(),
                point(row.centre),
                row.frame,
                row.remaining,
            )
        })
        .collect();
    rows.sort_by_key(|row| row.0);
    rows
}

fn restore(all_slots: Option<SavedEffect>, occupied: &[OccupiedSlot]) -> EffectSlots {
    let mut pool = EffectSlots::default();
    pool.0.fill(all_slots.map(SavedEffect::effect));
    for entry in occupied {
        let saved = SavedEffect {
            kind: entry.kind,
            centre: entry.centre,
            frame: entry.frame,
            remaining: entry.remaining,
        };
        assert!(entry.slot < pool.0.len());
        if let Some(slot) = pool.0.get_mut(entry.slot) {
            *slot = Some(saved.effect());
        }
    }
    pool
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Clips {
    #[serde(rename = "Smoke", default)]
    smoke: Vec<(u16, Frames)>,
    #[serde(rename = "SmallExplosion", default)]
    small_explosion: Vec<(u16, Frames)>,
}

impl Clips {
    const fn mounts(&self, kind: BurstKind) -> bool {
        match kind {
            BurstKind::Smoke => !self.smoke.is_empty(),
            BurstKind::SmallExplosion => !self.small_explosion.is_empty(),
        }
    }
}

/// The restored slots whose kind the vector mounts content for, which that content must admit.
fn mounted_slots(pool: &EffectSlots, mounted: &Clips) -> EffectSlots {
    let mut pool = pool.clone();
    for slot in &mut pool.0 {
        if slot.is_some_and(|effect| !mounted.mounts(effect.burst.kind)) {
            *slot = None;
        }
    }
    pool
}

/// A kind the vector gives no content for gets a clip no vector reaches.
fn clip(shows: &[(u16, Frames)]) -> EffectClip {
    let mut shows = shows.iter().map(|&(figure, hold)| (FigureId(figure), hold));
    let first = shows.next().unwrap_or((FigureId(u16::MAX), Frames::ONE));
    EffectClip::showing(first, shows)
}

const fn point([x, y]: [u16; 2]) -> RoomPoint {
    RoomPoint { x, y }
}

const fn displacement([dx, dy]: [i16; 2]) -> Displacement {
    Displacement { dx, dy }
}

const fn picture(request: FigureRequest) -> Picture {
    (request.figure.0, request.origin.x, request.origin.y)
}

impl Vector {
    fn actor_turn(
        &self,
        ran: RecordedFlag,
        shown: Option<(ShaftActor, FigureId)>,
    ) -> (ActorClock, Option<FigureRequest>) {
        let participation = if bool::from(ran) {
            Participation::Ran
        } else {
            Participation::Skipped
        };
        let mut clock = self.actor.map(ActorClock::from).unwrap_or_default();
        clock.advance(participation);
        let view = PreScrollView(point(self.lifetime_view.unwrap_or_default()));
        let visit = ActorDrawVisit::schedule(participation, shown, view);
        let request = visit
            .zip(self.draw_view)
            .and_then(|(visit, view)| visit.draw(&mut clock, DrawView(point(view))));
        if bool::from(self.refresh) {
            clock.refresh(participation);
        }
        (clock, request)
    }
}

fn actor_requests(vector: &Vector) -> Vec<FigureRequest> {
    let overlay = vector.overlay_actor.iter().map(|actor| {
        let geometry = ShaftActor::Overlay {
            centre: point(actor.centre),
            radius: actor.radius,
        };
        vector.actor_turn(actor.ran, Some((geometry, FigureId(actor.figure))))
    });
    let vents = vector
        .vents
        .iter()
        .map(|vent| vector.actor_turn(vent.ran, vent.shown()));
    let mut turns = overlay.chain(vents).peekable();
    if let Some(expected) = vector.after.actor {
        let actual = turns.peek().map(|(clock, _)| *clock).unwrap_or_default();
        assert_eq!(actual, expected.into(), "{} actor", vector.id);
    }
    turns.filter_map(|(_, request)| request).collect()
}

fn check_picture(vector: &Vector, mut requests: Vec<FigureRequest>) {
    if let Some((figure, x, y)) = vector.overlay {
        requests.push(FigureRequest {
            figure: FigureId(figure),
            origin: ScreenPoint { x, y },
            order: ShaftPictureOrder::Overlay,
        });
    }
    let contributions = requests
        .into_iter()
        .map(|request| ShaftContribution::<Picture>::Sprite {
            order: request.order,
            draw: picture(request),
        });
    let body = vector.samus.map(|draw| ShaftContribution::Sprite {
        order: ShaftPictureOrder::Body(BodyChoice::Ordinary),
        draw,
    });
    let opportunity = ShaftPictureOpportunity::for_turn(
        ShaftRoute::Play(true.into()),
        true.into(),
        ElevatorAtStart::Unlocked,
    );
    let composed = opportunity.compose(contributions.chain(body));
    assert!(
        matches!(composed, ShaftPicture::Prepare(_)),
        "{} expected a preparation",
        vector.id
    );
    let ShaftPicture::Prepare(ordered) = composed else {
        return;
    };
    let actual: Vec<_> = ordered
        .into_iter()
        .map(|row| match row {
            ShaftContribution::Sprite { draw, .. } | ShaftContribution::HorizontalDust(draw) => {
                draw
            }
        })
        .collect();
    if let Some(expected) = &vector.after.draw {
        assert_eq!(&actual, expected, "{} draw", vector.id);
    } else {
        assert!(actual.is_empty(), "{} should not draw", vector.id);
    }
}

#[test]
fn overlay_visit_survives_scrolling_without_rechecking_the_picture_window() {
    let centre = point([u16::MAX, 0]);
    let shown = (ShaftActor::Overlay { centre, radius: 1 }, FigureId(7));
    let mut clock = ActorClock { count: 1, shake: 2 };
    clock.advance(Participation::Ran);
    let pre_scroll = PreScrollView(point([0, 0]));
    let visit = ActorDrawVisit::schedule(Participation::Ran, Some(shown), pre_scroll);
    assert_eq!(clock, ActorClock { count: 2, shake: 2 });

    let mut restored = clock;
    let request = visit.and_then(|visit| visit.draw(&mut restored, DrawView(point([399, 0]))));
    assert_eq!(
        request,
        Some(FigureRequest {
            figure: FigureId(7),
            origin: ScreenPoint { x: -401, y: 0 },
            order: ShaftPictureOrder::Overlay,
        })
    );
    assert_eq!(restored, ActorClock { count: 2, shake: 1 });
}

pub fn run(vector: &Vector) {
    assert!(matches!(vector.source, Source::Constructed));
    assert!(!matches!(vector.observation.as_deref(), Some("")));
    let clips: EffectClips = enum_map! {
        BurstKind::Smoke => clip(&vector.clips.smoke),
        BurstKind::SmallExplosion => clip(&vector.clips.small_explosion),
    };
    let mut pool = restore(vector.all_slots, &vector.effects);
    assert!(
        mounted_slots(&pool, &vector.clips).admitted_by(&clips),
        "{} effects",
        vector.id
    );
    pool.accept(vector.bursts.iter().copied().map(Burst::from));
    if let Some(view) = vector.lifetime_view {
        pool.advance(PreScrollView(point(view)), &clips);
    }
    if let Some(expected) = &vector.after.effects {
        assert_eq!(
            projected(&pool),
            expected_slots(expected),
            "{} effects",
            vector.id
        );
    }
    let mut requests = actor_requests(vector);
    if let Some(view) = vector.draw_view {
        requests.extend(pool.pictures(
            DrawView(point(view)),
            displacement(vector.effect_shake.unwrap_or_default()),
            &clips,
        ));
    }
    check_picture(vector, requests);
}
