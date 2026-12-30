use core::num::Wrapping;

use actors::clock::{ActorClock, Participation};
use actors::effect::{
    ActiveEffect, Burst, BurstKind, EffectClip, EffectClips, EffectPlaces, EffectShow, EffectSlots,
};
use actors::population::roster::{
    ActorAction, ActorTurn, HeadActor, RoomActor, StationActor, StationActors,
};
use actors::population::rules::Rules;
use actors::population::stage::Stage;
use actors::shaft::overlay::{OverlayFigure, OverlayTurn, place_shaft_overlay};
use actors::shaft::picture::{
    BodyChoice, Displacement, DrawView, ElevatorAtStart, FigureId, FigureRequest, OverlayVisit,
    PreScrollView, RoomPoint, ScreenPoint, ShaftContribution, ShaftPicture,
    ShaftPictureOpportunity, ShaftPictureOrder, ShaftRoomWork, ShaftRoute,
};
use actors::shaft::{
    ActorDrawVisit, ActorPictures, ShaftDrawViews, ShownOverlay, VentDrawing, VentPicture,
};
use actors::vent::figures::VentDrawStyle;
use actors::vent::puff::VentFacing;
use actors::vent::{
    MountedVent, Vent, VentContent, VentDrawOffset, VentPhase, VentSetup, VentSight, VentTurn,
};
use enum_map::EnumMap;
use render::budget::Placing;
use render::piece::PieceOffset;
use render::sprite::{
    SpriteActorDepth, SpriteArtBase, SpriteClip, SpriteColourRow, SpriteFigure, SpriteLook,
    SpritePicture, SpritePiece, SpritePriority, SpriteRank, SpriteSize,
};
use serde::Deserialize;
use types::ceres_shaft::ShaftView;
use types::program::{At, Cursor, Frames, StepIndex, clip};
use types::quake::ActorShake;
use types::{Flip, Pair, Px};

use crate::{Entry, Source};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
struct PictureCells {
    figure: u16,
    x: i16,
    y: i16,
}

#[derive(Debug, PartialEq, Eq)]
struct Picture {
    figure: FigureId,
    place: Pair<i16>,
}

impl Picture {
    const fn from_cells(PictureCells { figure, x, y }: PictureCells) -> Self {
        Self {
            figure: FigureId(figure),
            place: Pair { x, y },
        }
    }

    const fn cells(self) -> PictureCells {
        let FigureId(figure) = self.figure;
        let Pair { x, y } = self.place;
        PictureCells { figure, x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ClockRefresh {
    Preserve,
    Refresh,
}

impl ClockRefresh {
    const fn shake(self) -> ActorShake {
        match self {
            Self::Preserve => ActorShake::Unasked,
            Self::Refresh => ActorShake::Asked,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vector {
    id: String,
    source: Source,
    pub(crate) entries: Vec<Entry>,
    observation: Option<String>,
    actor: Option<Clock>,
    #[serde(default)]
    vents: Vec<VentRow>,
    overlay_actor: Option<OverlayActor>,
    refresh: Option<ClockRefresh>,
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
    overlay: Option<PictureCells>,
    samus: Option<PictureCells>,
    after: After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    actor: Option<Clock>,
    effects: Option<Vec<OccupiedSlot>>,
    draw: Option<Vec<PictureCells>>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Clock {
    count: u16,
    shake: u16,
}

impl Clock {
    const fn clock(self) -> ActorClock {
        ActorClock {
            count: self.count,
            shake: self.shake,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VentRow {
    position: usize,
    participation: Participation,
    figure: Option<u16>,
    mount: Option<[u16; 2]>,
    offset: Option<[i16; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverlayActor {
    participation: Participation,
    figure: u16,
    centre: [u16; 2],
    radius: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum EffectKind {
    Smoke,
    SmallExplosion,
}

impl EffectKind {
    const fn burst(self) -> BurstKind {
        match self {
            Self::Smoke => BurstKind::Smoke,
            Self::SmallExplosion => BurstKind::SmallExplosion,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Arrival {
    kind: EffectKind,
    centre: [u16; 2],
}

impl Arrival {
    const fn burst(self) -> Burst {
        Burst {
            kind: self.kind.burst(),
            centre: point(self.centre),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedEffect {
    kind: EffectKind,
    centre: [u16; 2],
    showing: Option<Showing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Showing {
    frame: usize,
    remaining: Frames,
}

impl SavedEffect {
    fn effect(self) -> ActiveEffect {
        let cursor = match self.showing {
            Some(Showing { frame, remaining }) => Cursor {
                at: At::On(StepIndex(frame)),
                hold: remaining,
                counter: None,
            },
            None => clip::START,
        };
        ActiveEffect {
            burst: Arrival {
                kind: self.kind,
                centre: self.centre,
            }
            .burst(),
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
    showing: Option<Showing>,
}

#[derive(Debug, PartialEq, Eq)]
struct ProjectedSlot {
    slot: usize,
    kind: BurstKind,
    centre: RoomPoint,
    showing: Option<Showing>,
}

fn projected(pool: &EffectSlots) -> Vec<ProjectedSlot> {
    pool.places()
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(slot, effect)| effect.map(|active| projected_slot(slot, active)))
        .collect()
}

fn projected_slot(slot: usize, active_effect: ActiveEffect) -> ProjectedSlot {
    let showing = match active_effect.cursor.at {
        At::Before(_) => None,
        At::On(StepIndex(frame)) => Some(Showing {
            frame,
            remaining: active_effect.cursor.hold,
        }),
    };
    ProjectedSlot {
        slot,
        kind: active_effect.burst.kind,
        centre: active_effect.burst.centre,
        showing,
    }
}

const fn slot_order(row: &ProjectedSlot) -> usize {
    row.slot
}

fn expected_slots(rows: &[OccupiedSlot]) -> Vec<ProjectedSlot> {
    let projected = rows.iter().map(|row| ProjectedSlot {
        slot: row.slot,
        kind: row.kind.burst(),
        centre: point(row.centre),
        showing: row.showing,
    });
    sorted_by_key(projected.collect(), slot_order)
}

fn sorted_by_key<T, K: Ord>(mut items: Vec<T>, key: impl FnMut(&T) -> K) -> Vec<T> {
    items.sort_by_key(key);
    items
}

fn restore(all_slots: Option<SavedEffect>, occupied: &[OccupiedSlot]) -> EffectSlots {
    let empty = all_slots.map(SavedEffect::effect);
    let places: EffectPlaces =
        std::array::from_fn(
            |index| match occupied.iter().rfind(|entry| entry.slot == index) {
                Some(entry) => Some(saved_effect(entry).effect()),
                None => empty,
            },
        );
    assert_eq!(
        occupied.iter().position(|entry| entry.slot >= places.len()),
        None,
        "a saved effect names a slot in the pool"
    );
    EffectSlots::from(places)
}

const fn saved_effect(entry: &OccupiedSlot) -> SavedEffect {
    SavedEffect {
        kind: entry.kind,
        centre: entry.centre,
        showing: entry.showing,
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Clips {
    #[serde(rename = "Smoke", default)]
    smoke: Vec<ClipShow>,
    #[serde(rename = "SmallExplosion", default)]
    small_explosion: Vec<ClipShow>,
}

#[derive(Clone, Copy, Deserialize)]
struct ClipShow {
    figure: u16,
    hold: Frames,
}

impl Clips {
    const fn has_clip(&self, kind: BurstKind) -> bool {
        match kind {
            BurstKind::Smoke => !self.smoke.is_empty(),
            BurstKind::SmallExplosion => !self.small_explosion.is_empty(),
        }
    }
}

fn mounted_slots(pool: &EffectSlots, mounted: &Clips) -> EffectSlots {
    let places = pool
        .places()
        .map(|slot| slot.filter(|effect| mounted.has_clip(effect.burst.kind)));
    EffectSlots::from(places)
}

const UNSHOWN_EFFECT: EffectShow = EffectShow {
    figure: FigureId(u16::MAX),
    hold: Frames::ONE,
};

fn clip(shows: &[ClipShow]) -> EffectClip {
    let mut frames = shows.iter().map(|show| EffectShow {
        figure: FigureId(show.figure),
        hold: show.hold,
    });
    let first = frames.next().unwrap_or(UNSHOWN_EFFECT);
    EffectClip::showing(first, &frames.collect::<Vec<EffectShow>>())
}

const fn point([x, y]: [u16; 2]) -> RoomPoint {
    RoomPoint { x, y }
}

const fn displacement([dx, dy]: [i16; 2]) -> Displacement {
    Displacement { dx, dy }
}

const fn picture(request: FigureRequest) -> Picture {
    let ScreenPoint { x, y } = request.origin;
    Picture {
        figure: request.figure,
        place: Pair { x, y },
    }
}

const fn sprite_contribution(request: FigureRequest) -> ShaftContribution<Picture, Picture> {
    ShaftContribution::Sprite {
        order: request.order,
        draw: picture(request),
    }
}

const fn pixels([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

struct OverlayVisitObservation {
    clock: ActorClock,
    request: Option<FigureRequest>,
}

struct VentVisits {
    vent_clock: ActorClock,
    pictures: Vec<ShaftContribution<Picture, Picture>>,
}

struct MountedVisit {
    mounted: MountedVent,
    turn: VentTurn,
}

struct PlacedVisit {
    at: actors::slots::Slot,
    visit: MountedVisit,
}

impl PlacedVisit {
    fn actor_turn(&self) -> ActorTurn {
        ActorTurn::new(self.at, ActorAction::Vent(self.visit.turn))
    }

    fn mount(self, mut roster: Vec<StationActor>) -> Vec<StationActor> {
        let mounted = self.visit.mounted;
        roster.resize(
            self.at.index(),
            StationActor::Room(RoomActor::Vent(mounted.vent)),
        );
        roster.push(StationActor::Room(RoomActor::MountedVent(mounted)));
        roster
    }
}

impl Vector {
    fn overlay_request(&self, actor: &OverlayActor) -> OverlayVisitObservation {
        let participation = actor.participation;
        let mut clock = self.actor.map(Clock::clock).unwrap_or_default();
        clock.advance(participation);
        let visit = ActorDrawVisit::schedule(
            participation,
            Some(OverlayFigure {
                anchor: pixels(actor.centre),
                figure: FigureId(actor.figure),
            }),
            actor.radius,
            PreScrollView(point(self.lifetime_view.unwrap_or_default())),
        );
        let request = visit
            .zip(self.draw_view)
            .map(|(current, view)| current.draw(&mut clock, DrawView(point(view))));
        if self.refresh == Some(ClockRefresh::Refresh) {
            clock.refresh(participation);
        }
        OverlayVisitObservation { clock, request }
    }

    fn vent_requests(&self) -> VentVisits {
        let incoming = self.actor.map(Clock::clock).unwrap_or_default();
        let rows: Vec<&VentRow> = self.vents.iter().collect();
        let vents = sorted_by_key(rows, |vent| vent.position);
        let mut content = crate::vent_fixture::vent_content();
        let placed: Vec<PlacedVisit> = vents
            .into_iter()
            .enumerate()
            .map(|(index, row)| PlacedVisit {
                at: station_slot(row.position).unwrap(),
                visit: row.turn(index, incoming, &mut content),
            })
            .collect();
        let turns: Vec<ActorTurn> = placed.iter().map(PlacedVisit::actor_turn).collect();
        let head = StationActor::Head(Box::new(HeadActor::Overlay(
            place_shaft_overlay(Stage::Escape, pixels([0, 0])).overlay,
        )));
        let roster = placed
            .into_iter()
            .fold(Vec::from([head]), |roster, visit| visit.mount(roster));
        let mut actors = StationActors::new(roster).unwrap();
        let refresh = self.refresh.unwrap_or(ClockRefresh::Preserve).shake();
        let pictures = self
            .draw_view
            .map(|draw| resolve_vents(&mut actors, &turns, draw_views(draw, refresh), &content))
            .unwrap_or_default();
        let vent_clock = self.vent_clock(&mut actors, incoming);
        VentVisits {
            vent_clock,
            pictures,
        }
    }

    fn vent_clock(&self, actors: &mut StationActors, incoming: ActorClock) -> ActorClock {
        match self.vents.first() {
            Some(first) => {
                let at = station_slot(first.position).unwrap();
                actors.mounted_vent_mut(at).unwrap().clock
            }
            None => incoming,
        }
    }
}

const fn draw_views(draw: [u16; 2], refresh: ActorShake) -> ShaftDrawViews {
    ShaftDrawViews {
        before: PreScrollView(point([0, 0])),
        draw: DrawView(point(draw)),
        refresh,
    }
}

impl VentRow {
    fn playing_vent(&self, index: usize, content: &mut VentContent) -> Vent {
        let anchor = pixels(self.mount.unwrap_or_default());
        let facing = VentFacing::Left;
        let hold = Frames::of::<2>();
        let program = content.programs.for_facing(facing);
        let cursor = match self.figure {
            Some(id) => {
                content.figures.puffs[facing]
                    .get_mut(index)
                    .expect("a puff figure")
                    .clone_from(&test_puff(id));
                program.puff_cursor(index.saturating_add(1), hold)
            }
            None => program.rest_cursor(hold),
        };
        Vent {
            facing,
            position: anchor,
            phase: VentPhase::Playing(cursor.unwrap()),
        }
    }

    fn turn(&self, index: usize, clock: ActorClock, content: &mut VentContent) -> MountedVisit {
        let vent = self.playing_vent(index, content);
        let anchor = vent.position;
        let mut mounted = MountedVent {
            clock,
            ..MountedVent::new(vent)
        };
        let camera = if self.participation == Participation::Ran {
            anchor
        } else {
            Pair {
                x: anchor.x + Wrapping(9),
                y: anchor.y,
            }
        };
        let view = ShaftView {
            pivot: anchor,
            matrix: [256, 0, 0, 256],
        };
        let participation = mounted.run(
            VentSight { camera, view },
            None,
            VentSetup {
                content,
                rules: Rules::default(),
            },
        );
        assert_eq!(participation.participation(), self.participation);
        let [x, y] = self.offset.unwrap_or_default().map(i32::from);
        MountedVisit {
            mounted: MountedVent {
                offset: VentDrawOffset(Pair { x, y }),
                ..mounted
            },
            turn: VentTurn::Mounted(participation),
        }
    }
}

fn test_puff(id: u16) -> SpriteFigure {
    SpriteFigure::new(
        Vec::from([SpritePiece {
            offset: PieceOffset::new(0, 0).unwrap(),
            look: SpriteLook {
                picture: SpritePicture::new(id).unwrap(),
                size: SpriteSize::Small,
                colour_row: SpriteColourRow::FIRST,
                priority: SpritePriority::BEHIND_ALL,
                flip: Flip::None,
            },
        }]),
        Vec::new(),
    )
    .unwrap()
}

fn resolve_vents(
    actors: &mut StationActors,
    turns: &[ActorTurn],
    views: ShaftDrawViews,
    content: &VentContent,
) -> Vec<ShaftContribution<Picture, Picture>> {
    let overlay = OverlayTurn {
        figure: None,
        lights: None,
        burst: None,
        start_rotation: None,
    };
    let style = VentDrawStyle {
        depth: SpriteActorDepth::new(3).unwrap(),
        rank: SpriteRank::of::<0>(),
        colour_row: SpriteColourRow::FIRST,
        art_base: SpriteArtBase::ZERO,
        placing: Placing::Wrapping,
        clip: SpriteClip::Wraps,
    };
    let shown = ShownOverlay {
        turn: overlay,
        radius: 0,
    };
    let drawing = VentDrawing {
        views,
        content,
        style: |_| style,
    };
    ActorPictures::resolve(actors, shown, turns, &drawing)
        .unwrap()
        .vents
        .into_iter()
        .map(|picture| vent_contribution(&picture))
        .collect()
}

fn vent_contribution(picture: &VentPicture) -> ShaftContribution<Picture, Picture> {
    let figure = picture
        .request
        .figure
        .pieces()
        .first()
        .expect("a vent figure has a piece")
        .look
        .picture
        .get();
    ShaftContribution::Sprite {
        order: ShaftPictureOrder::Vent(picture.slot),
        draw: Picture {
            figure: FigureId(figure),
            place: picture.request.place,
        },
    }
}

fn actor_requests(vector: &Vector) -> Vec<ShaftContribution<Picture, Picture>> {
    let VentVisits {
        vent_clock,
        mut pictures,
    } = vector.vent_requests();
    let overlay_clock = match vector.overlay_actor.as_ref() {
        Some(actor) => {
            let OverlayVisitObservation { clock, request } = vector.overlay_request(actor);
            pictures.extend(request.map(sprite_contribution));
            Some(clock)
        }
        None => None,
    };
    if let Some(expected) = vector.after.actor {
        assert_eq!(
            overlay_clock.unwrap_or(vent_clock),
            expected.clock(),
            "{} actor",
            vector.id
        );
    }
    pictures
}

fn check_picture(vector: &Vector, mut requests: Vec<ShaftContribution<Picture, Picture>>) {
    requests.extend(vector.overlay.map(|draw| ShaftContribution::Sprite {
        order: ShaftPictureOrder::Overlay,
        draw: Picture::from_cells(draw),
    }));
    let body = vector.samus.map(|draw| ShaftContribution::Sprite {
        order: ShaftPictureOrder::Body(BodyChoice::Ordinary),
        draw: Picture::from_cells(draw),
    });
    let opportunity = ShaftPictureOpportunity::for_turn(
        ShaftRoute::Play(ShaftRoomWork::Continued),
        OverlayVisit::Visited,
        ElevatorAtStart::Unlocked,
    );
    let composed = opportunity.compose(Vec::from_iter(requests.into_iter().chain(body)));
    assert_ne!(
        composed,
        ShaftPicture::Hold,
        "{} expected a preparation",
        vector.id
    );
    let ordered = match composed {
        ShaftPicture::Prepare(ordered) => ordered,
        ShaftPicture::Hold => Vec::new(),
    };
    let actual = Vec::from_iter(ordered.into_iter().map(|row| match row {
        ShaftContribution::Sprite { draw, .. } | ShaftContribution::HorizontalDust(draw) => {
            draw.cells()
        }
    }));
    match &vector.after.draw {
        Some(expected) => {
            assert_eq!(&actual, expected, "{} draw", vector.id);
        }
        None => {
            assert_eq!(actual.len(), 0, "{} should not draw", vector.id);
        }
    }
}

pub(crate) fn station_slot(ordinal: usize) -> Option<actors::slots::Slot> {
    let slot = u8::try_from(ordinal).ok().and_then(StationActors::slot);
    assert_ne!(slot, None, "a vector vent sits in a station slot");
    slot
}

#[test]
fn overlay_visit_survives_scrolling_without_rechecking_the_picture_window() {
    let centre = point([u16::MAX, 0]);
    let shown = OverlayFigure {
        anchor: pixels([centre.x, centre.y]),
        figure: FigureId(7),
    };
    let mut clock = ActorClock { count: 1, shake: 2 };
    clock.advance(Participation::Ran);
    let pre_scroll = PreScrollView(point([0, 0]));
    let visit = ActorDrawVisit::schedule(Participation::Ran, Some(shown), 1, pre_scroll);
    assert_eq!(clock, ActorClock { count: 2, shake: 2 });

    let mut restored = clock;
    let request = visit.map(|current| current.draw(&mut restored, DrawView(point([399, 0]))));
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

fn advanced_pool(vector: &Vector, clips: &EffectClips) -> EffectSlots {
    let mut pool = restore(vector.all_slots, &vector.effects);
    let mounted = mounted_slots(&pool, &vector.clips);
    assert_eq!(
        Some(&mounted).filter(|slots| slots.is_admitted_by(clips)),
        Some(&mounted),
        "{} effects",
        vector.id
    );
    pool.accept(
        &vector
            .bursts
            .iter()
            .copied()
            .map(Arrival::burst)
            .collect::<Vec<Burst>>(),
    );
    if let Some(view) = vector.lifetime_view {
        pool.advance(PreScrollView(point(view)), clips);
    }
    if let Some(expected) = &vector.after.effects {
        assert_eq!(
            projected(&pool),
            expected_slots(expected),
            "{} effects",
            vector.id
        );
    }
    pool
}

pub(crate) fn run(vector: &Vector) {
    assert_eq!(vector.source, Source::Constructed);
    assert_ne!(vector.observation.as_deref(), Some(""));

    let clips: EffectClips = EnumMap::from_array([
        clip(&vector.clips.smoke),
        clip(&vector.clips.small_explosion),
    ]);
    let pool = advanced_pool(vector, &clips);
    let mut requests = actor_requests(vector);
    if let Some(view) = vector.draw_view {
        requests.extend(
            pool.pictures(
                DrawView(point(view)),
                displacement(vector.effect_shake.unwrap_or_default()),
                &clips,
            )
            .into_iter()
            .map(sprite_contribution),
        );
    }
    check_picture(vector, requests);
}
