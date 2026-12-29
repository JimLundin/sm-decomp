use core::num::NonZeroU8;

use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::clock::{ActorClock, Participation};
use actors::door::DoorProgram;
use actors::passage_fade::FadeSteps;
use actors::population::TurnInputs;
use actors::population::contact::Her;
use actors::population::roster::{
    ActorTurn, ActorsFrame, FrameStart, HeadActor, HerPresence, RoomActor, StationActor,
    StationActors, StationProgress,
};
use actors::population::rules::Rules;
use actors::population::stage::Stage;
use actors::shaft::lights::LightsInputs;
use actors::shaft::overlay::{OverlayTurn, ShaftOverlay, ShaftOverlayPhase, place_shaft_overlay};
use actors::shaft::picture::{DrawView, PreScrollView};
use actors::shaft::rotation::{ShaftRotation, ShaftRotationMode, TiltDirection};
use actors::shaft::{ActorPictures, ShaftDrawViews, ShownOverlay, VentDrawing};
use actors::slots::Slot;
use actors::vent::program::{
    VentFamily, VentHold, VentPicture, VentProgram, VentPrograms, VentShow,
};
use actors::vent::puff::PuffFigure;
use actors::vent::puff::VentFacing;
use actors::vent::{
    FirstPuffWait, MountedVent, Vent, VentContent, VentDrawOffset, VentMount, VentPhase,
};
use actors::{
    ActorFamily, Population, PopulationAnswer, PopulationEntry, PopulationFrame, ScopedFrameStart,
    SupplementaryActors, answer_population, take_population_turn,
};
use render::budget;
use render::sprite::{SpriteDrawRequest, SpriteFrameOrder, frame};
use serde::{Deserialize, Serialize};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use types::ceres_shaft::ShaftView;
use types::program::{At, Cursor, Frames, Step, StepIndex, Times};
use types::quake::ActorShake;
use types::{Pair, Px, Side};

use super::figure_vectors::{PuffRow, VENT_STYLE, drawn_point, puff_figures, slot_vent_style};
use super::population::{PALETTE_OWNERS, colour_sets};
use super::shaft::reference_overlay_program;
use super::source::Source;
use crate::ProgramAdvance;
use crate::support::population::VentPlacement;
use crate::vent_fixture::visible_vent_shows;
use crate::{HerRow, HitRow, hit_row, point, ridley_content, stand_in_content};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SteamProgramVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    before: Option<SavedVent>,
    #[serde(default)]
    authored: Vec<AuthoredShow>,
    #[serde(default)]
    figures: Vec<PuffRow>,
    restore_after: Option<Vec<usize>>,
    steps: Option<Vec<TurnRow>>,
    invalid: Option<Vec<InvalidRestore>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredShow {
    facing: VentFacing,
    row: usize,
    figure: Option<PuffFigure>,
    hold: Option<Frames>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum PhaseName {
    Placed,
    Waiting,
    Puffing,
    Resting,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedVent {
    facing: VentFacing,
    anchor: [u16; 2],
    phase: PhaseName,
    hold: Frames,
    row: Option<usize>,
    mounted: Option<VentPlacement>,
    clock: Option<u16>,
    offset: Option<[i32; 2]>,
}

impl SavedVent {
    fn phase(&self, program: &VentProgram) -> VentPhase {
        let wait = || FirstPuffWait::new(u8::try_from(self.hold.get()).unwrap()).unwrap();
        let phase = match (self.phase, self.row) {
            (PhaseName::Placed, None) => Some(VentPhase::Placed(wait())),
            (PhaseName::Waiting, None) => Some(VentPhase::AwaitingFirstPuff(wait())),
            (PhaseName::Puffing, Some(row)) => Some(VentPhase::Playing(
                program.puff_cursor(row, self.hold).unwrap(),
            )),
            (PhaseName::Resting, None) => {
                Some(VentPhase::Playing(program.rest_cursor(self.hold).unwrap()))
            }
            _ => None,
        };
        phase.expect("only a visible restore names a row")
    }

    fn roster(&self, at: Slot, programs: &VentPrograms) -> StationActors {
        let vent = Vent {
            facing: self.facing,
            position: point(self.anchor),
            phase: self.phase(programs.for_facing(self.facing)),
        }
        .restore(programs)
        .unwrap();
        let head = self.head(vent.position);
        let doors = crate::door_fixture::reference();
        let filler = at.index().saturating_sub(head.as_slice().len());
        let actor = self.room_actor(vent);
        let occupants = head
            .into_iter()
            .chain((0..filler).map(|_| left_door(vent.position, &doors)))
            .chain([StationActor::Room(actor)])
            .collect();
        StationActors::new(occupants).unwrap()
    }

    fn placement(&self) -> VentPlacement {
        self.mounted.unwrap_or(VentPlacement::Floor)
    }

    fn head(&self, position: Pair<Px>) -> Option<StationActor> {
        match self.placement() {
            VentPlacement::Shaft => {
                let placed = place_shaft_overlay(Stage::Escape, position).overlay;
                let overlay = ShaftOverlay {
                    phase: ShaftOverlayPhase::Hidden,
                    picture: None,
                    ..placed
                };
                Some(StationActor::Head(Box::new(HeadActor::Overlay(overlay))))
            }
            VentPlacement::Floor => None,
        }
    }

    fn room_actor(&self, vent: Vent) -> RoomActor {
        match (self.placement(), self.clock, self.offset) {
            (VentPlacement::Shaft, Some(count), Some([x, y])) => {
                Some(RoomActor::MountedVent(MountedVent {
                    vent,
                    offset: VentDrawOffset(Pair { x, y }),
                    clock: ActorClock { count, shake: 0 },
                }))
            }
            (VentPlacement::Floor, None, None) => Some(RoomActor::Vent(vent)),
            _ => None,
        }
        .expect("a mounted restore names its clock and offset")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnRow {
    camera: Option<[u16; 2]>,
    advance: Option<ProgramAdvance>,
    steam_rest: Option<NonZeroU8>,
    her: Option<HerRow>,
    view: Option<ViewRow>,
    replacement: Option<Replacement>,
    after: Observed,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewRow {
    pivot: [u16; 2],
    diagonal: i16,
    cross: i16,
}

impl ViewRow {
    fn view(&self) -> ShaftView {
        ShaftView {
            pivot: point(self.pivot),
            matrix: [
                self.diagonal,
                self.cross,
                self.cross.wrapping_neg(),
                self.diagonal,
            ],
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    facing: VentFacing,
    anchor: [u16; 2],
    random: u16,
    slot: u8,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum Opportunity {
    Held,
    Skipped,
    Ran,
    Placed,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Observed {
    phase: PhaseName,
    hold: u16,
    row: Option<usize>,
    figure: Option<PuffFigure>,
    participation: Opportunity,
    clock: Option<u16>,
    offset: Option<[i32; 2]>,
    hit: Option<HitRow>,
    draw_figure: Option<PuffFigure>,
    draw_origin: Option<[i16; 2]>,
    draw_piece: Option<[u16; 3]>,
    random: Option<u16>,
}

struct VentPosition {
    phase: PhaseName,
    hold: u16,
    row: Option<usize>,
    figure: Option<PuffFigure>,
}

impl VentPosition {
    fn observing(vent: &Vent, programs: &VentPrograms) -> Self {
        match vent.phase {
            VentPhase::Placed(wait) => Self::waiting(PhaseName::Placed, u16::from(wait.runs())),
            VentPhase::AwaitingFirstPuff(wait) => {
                Self::waiting(PhaseName::Waiting, u16::from(wait.runs()))
            }
            VentPhase::Playing(cursor) => {
                Self::drawing(programs.for_facing(vent.facing).picture(cursor).unwrap())
            }
        }
    }

    const fn waiting(phase: PhaseName, hold: u16) -> Self {
        Self {
            phase,
            hold,
            row: None,
            figure: None,
        }
    }

    fn drawing(picture: VentPicture) -> Self {
        match picture {
            VentPicture::Puff { row, figure, hold } => Self {
                phase: PhaseName::Puffing,
                hold: hold.get(),
                row: Some(row),
                figure: Some(figure),
            },
            VentPicture::Rest { hold } => Self::waiting(PhaseName::Resting, hold.get()),
        }
    }
}

struct SeenVent {
    vent: Vent,
    clock: Option<u16>,
    offset: Option<[i32; 2]>,
}

impl SeenVent {
    const fn of(actor: RoomActor) -> Option<Self> {
        match actor {
            RoomActor::Vent(vent) => Some(Self {
                vent,
                clock: None,
                offset: None,
            }),
            RoomActor::MountedVent(mounted) => {
                let VentDrawOffset(Pair { x, y }) = mounted.offset;
                Some(Self {
                    vent: mounted.vent,
                    clock: Some(mounted.clock.count),
                    offset: Some([x, y]),
                })
            }
            RoomActor::Door(_) => None,
        }
    }
}

impl Observed {
    fn new(actor: RoomActor, programs: &VentPrograms, participation: Opportunity) -> Self {
        let SeenVent {
            vent,
            clock,
            offset,
        } = SeenVent::of(actor).expect("the slot holds a vent");
        let VentPosition {
            phase,
            hold,
            row,
            figure,
        } = VentPosition::observing(&vent, programs);
        Self {
            phase,
            hold,
            row,
            figure,
            participation,
            clock,
            offset,
            hit: None,
            draw_figure: None,
            draw_origin: None,
            draw_piece: None,
            random: None,
        }
    }

    fn add_draw(&mut self, request: SpriteDrawRequest<'_>, vent: &Vent, content: &VentContent) {
        let figure = self.figure.expect("the draw names the outgoing figure");
        assert_eq!(
            core::ptr::from_ref(request.figure),
            core::ptr::from_ref(content.figures.puff(vent.facing, figure))
        );
        self.draw_figure = Some(figure);
        self.draw_origin = Some([request.place.x, request.place.y]);
        let picture = frame(
            budget::Rules::REFERENCE,
            &SpriteFrameOrder::only(request.layer),
            &[request],
        );
        assert_eq!(
            picture.writes.get(1),
            None,
            "a test figure has at most one piece"
        );
        self.draw_piece = picture.writes.first().map(drawn_point);
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
struct Checkpoint {
    actors: StationActors,
    station: StationProgress,
    rotation: Option<ShaftRotation>,
    random: RandomNumber,
}

struct Room {
    actors: StationActors,
    station: StationProgress,
    at: Slot,
    rotation: Option<ShaftRotation>,
    random: RandomNumber,
}

#[derive(Clone, Copy)]
struct OfferedVent {
    vent: Vent,
    participation: Participation,
}

struct StationDraw {
    frame: ActorsFrame,
    overlay: Option<OverlayTurn>,
}

struct VentDraw {
    camera: Pair<Px>,
    offered: OfferedVent,
}

impl Room {
    fn vent(&self) -> RoomActor {
        self.actors
            .get(self.at)
            .and_then(room_actor)
            .copied()
            .expect("the vent occupies its station slot")
    }

    fn receive_view(&mut self, step: &TurnRow) {
        let offered = step
            .view
            .as_ref()
            .filter(|_| step.advance != Some(ProgramAdvance::Skipped));
        if let Some(view) = offered {
            self.rotation = Some(ShaftRotation {
                view: view.view(),
                ..self.rotation.expect("the shaft is turning")
            });
        }
    }

    fn restore_at(&mut self, cut: Option<usize>, programs: &VentPrograms) {
        if cut.is_some() {
            self.restore_checkpoint(programs);
        }
    }

    fn restore_checkpoint(&mut self, programs: &VentPrograms) {
        let before = Checkpoint {
            actors: self.actors.clone(),
            station: self.station,
            rotation: self.rotation,
            random: self.random,
        };
        let saved: Checkpoint = toml::from_str(&toml::to_string(&before).unwrap()).unwrap();
        let actors = Some(&saved.actors);
        assert_eq!(
            actors
                .filter(|kept| kept.can_accept_shaft(saved.station.stage, saved.rotation.as_ref())),
            actors
        );
        assert_eq!(
            actors.filter(|admitted| admitted.can_restore_vents(programs)),
            actors
        );
        assert_eq!(
            actors.filter(|admitted| admitted.is_overlay_admitted(&reference_overlay_program())),
            actors
        );
        assert_eq!(
            actors.filter(|admitted| admitted.can_restore_doors(&crate::door_fixture::reference())),
            actors
        );
        assert_eq!(saved, before);
        self.actors = saved.actors;
        self.station = saved.station;
        self.rotation = saved.rotation;
        self.random = saved.random;
    }

    fn replace(&mut self, replacement: &Replacement) {
        assert_eq!(self.at.ordinal(), replacement.slot);
        assert_ne!(
            self.actors
                .mounted_vents()
                .into_iter()
                .find(|&(slot, _)| slot == self.at),
            None
        );
        let place = point(replacement.anchor);
        let population = replacement.population();
        let PopulationAnswer {
            placement: placed,
            reply,
        } = answer_population(
            &population,
            self.station,
            &colour_sets(),
            &crate::door_fixture::reference(),
        )
        .unwrap();
        assert_eq!(reply.draws, 1);
        self.random = drawn_random(population.random, reply.draws);
        self.actors.leave();
        assert_eq!(
            self.actors.get(self.at),
            None,
            "self.actors.get(self.at) must be None"
        );
        self.station = self.actors.arrive(placed.actors, None, placed.station);
        self.rotation = None;
        let vent = floor_vent(self.vent()).expect("a fresh unmounted vent occupies the old slot");
        assert_eq!((vent.facing, vent.position), (replacement.facing, place));
        assert_eq!(
            self.actors.mounted_vents().into_iter().next(),
            None,
            "self.actors.mounted_vents().next() must be None"
        );
    }

    fn step(&mut self, row: &TurnRow, content: &VentContent) -> Observed {
        match &row.replacement {
            Some(replacement) => self.replace_observed(row, replacement, content),
            None => self.advance(row, content),
        }
    }

    fn replace_observed(
        &mut self,
        row: &TurnRow,
        replacement: &Replacement,
        content: &VentContent,
    ) -> Observed {
        assert_eq!(row.camera, None);
        assert_eq!(row.advance, None);
        assert_eq!(row.steam_rest, None);
        assert_eq!(row.her.as_ref().map(|her| her.position), None);
        assert_eq!(row.view, None);
        self.replace(replacement);
        let placed = Observed::new(self.vent(), &content.programs, Opportunity::Placed);
        let RandomNumber(drawn) = self.random;
        Observed {
            random: Some(drawn),
            ..placed
        }
    }

    fn advance(&mut self, row: &TurnRow, content: &VentContent) -> Observed {
        let camera = point(row.camera.unwrap());
        if row.advance == Some(ProgramAdvance::Skipped) {
            Observed::new(self.vent(), &content.programs, Opportunity::Held)
        } else {
            self.offer(row, camera, content)
        }
    }

    fn offer(&mut self, row: &TurnRow, camera: Pair<Px>, content: &VentContent) -> Observed {
        let taken = self.take_turn(row, camera, content);
        let turn = taken
            .frame
            .turns
            .iter()
            .find(|turn| turn.at == self.at)
            .unwrap();
        let offered = self.offered(turn, camera);
        let before_draw = Observed::new(
            self.vent(),
            &content.programs,
            match offered.participation {
                Participation::Ran => Opportunity::Ran,
                Participation::Skipped => Opportunity::Skipped,
            },
        );
        let mut observed = Observed {
            hit: taken.frame.steam_hit(&self.actors).map(hit_row),
            ..before_draw
        };
        if let Some(request) = self.draw(taken, VentDraw { camera, offered }, content) {
            observed.add_draw(request, &offered.vent, content);
        }
        observed
    }

    fn take_turn(&mut self, row: &TurnRow, camera: Pair<Px>, content: &VentContent) -> StationDraw {
        let her = turn_her(row);
        let RandomNumber(drawn) = self.random;
        let start = self.frame_start(her.map(|player| player.position).unwrap_or(camera));
        let rules = turn_rules(row);
        let inputs = TurnInputs {
            ridley: None,
            ridley_content: &ridley_content(&stand_in_content()),
            door_program: &crate::door_fixture::reference(),
            vent_content: content,
            overlay_program: &reference_overlay_program(),
            owners: PALETTE_OWNERS,
            warning: None,
            lights: self.lights(),
            camera,
            contact: her,
            view: self.rotation.as_ref().map(|rotation| rotation.view),
            drawn,
            rules: &rules,
        };
        let PopulationFrame {
            actors,
            station,
            overlay,
            ..
        } = take_population_turn(
            &self.actors,
            &SupplementaryActors::empty(),
            ScopedFrameStart::room(start),
            inputs,
        )
        .unwrap();
        self.actors = actors;
        self.station = station.progress;
        assert_eq!(station.random, drawn);
        StationDraw {
            frame: station,
            overlay,
        }
    }

    fn frame_start(&self, her: Pair<Px>) -> FrameStart {
        let RandomNumber(drawn) = self.random;
        FrameStart {
            her,
            presence: HerPresence::InTheRoom,
            progress: self.station,
            shake_frames_left: 0,
            random: drawn,
        }
    }

    fn lights(&self) -> Option<LightsInputs> {
        self.actors.overlay().map(|_| LightsInputs {
            finished_frames: 0,
            fade_steps_taken: FadeSteps::NONE,
            stage: self.station.stage,
        })
    }

    fn offered(&self, turn: &ActorTurn, camera: Pair<Px>) -> OfferedVent {
        match self.vent() {
            RoomActor::Vent(vent) => Some(OfferedVent {
                vent,
                participation: if vent.is_in_view(camera) {
                    Participation::Ran
                } else {
                    Participation::Skipped
                },
            }),
            RoomActor::MountedVent(mounted) => Some(OfferedVent {
                vent: mounted.vent,
                participation: turn.vent().unwrap().mounted().unwrap().participation(),
            }),
            RoomActor::Door(_) => None,
        }
        .expect("the slot holds a vent")
    }

    fn draw<'content>(
        &mut self,
        StationDraw {
            frame: station,
            overlay,
        }: StationDraw,
        VentDraw { camera, offered }: VentDraw,
        content: &'content VentContent,
    ) -> Option<SpriteDrawRequest<'content>> {
        let Some(shown) = overlay else {
            return floor_request(offered, content);
        };
        let views = ShaftDrawViews {
            before: PreScrollView(camera.into()),
            draw: DrawView(point([0, 0]).into()),
            refresh: ActorShake::Unasked,
        };
        let pictures = ActorPictures::resolve(
            &mut self.actors,
            ShownOverlay {
                turn: shown,
                radius: 0,
            },
            &station.turns,
            &VentDrawing {
                views,
                content,
                style: slot_vent_style,
            },
        )
        .unwrap();
        pictures
            .vents
            .into_iter()
            .find(|&(at, _)| at == self.at)
            .map(|(_, request)| request)
    }
}

impl Replacement {
    fn population(&self) -> Population {
        let place = point(self.anchor);
        let entries = [
            ActorFamily::Door(Side::Left),
            ActorFamily::Door(Side::Right),
            ActorFamily::Vent(VentMount::Facing(self.facing)),
        ]
        .into_iter()
        .map(|family| PopulationEntry { family, place })
        .collect();
        Population {
            entries,
            random: RandomNumber(self.random),
        }
    }
}

const fn room_actor(occupant: &StationActor) -> Option<&RoomActor> {
    match occupant {
        StationActor::Room(actor) => Some(actor),
        StationActor::Head(_) => None,
    }
}

const fn floor_vent(actor: RoomActor) -> Option<Vent> {
    match actor {
        RoomActor::Vent(vent) => Some(vent),
        RoomActor::Door(_) | RoomActor::MountedVent(_) => None,
    }
}

fn turn_her(row: &TurnRow) -> Option<Her> {
    row.her.as_ref().map(|her| Her {
        position: point(her.position),
        body: point(her.body),
        protection: her.protection,
    })
}

fn turn_rules(row: &TurnRow) -> Rules {
    let reference = Rules::default();
    Rules {
        steam_rest: match row.steam_rest {
            Some(rest) => rest,
            None => reference.steam_rest,
        },
        ..reference
    }
}

fn drawn_random(incoming: RandomNumber, draws: u16) -> RandomNumber {
    let mut random = RandomSequence { number: incoming };
    for _ in 0..draws {
        let _ = advance_random(&mut random);
    }
    random.number
}

fn left_door(position: Pair<Px>, doors: &DoorProgram) -> StationActor {
    let door = actors::door::CeresDoor::place(
        actors::door::DoorVariant::DoorLeft,
        position,
        Stage::Escape,
        doors,
    )
    .door;
    StationActor::Room(RoomActor::Door(door))
}

fn floor_request(offered: OfferedVent, content: &VentContent) -> Option<SpriteDrawRequest<'_>> {
    match offered.participation {
        Participation::Ran => {
            let [x, y] = crate::point_row(offered.vent.position)
                .map(|axis| i16::from_le_bytes(axis.to_le_bytes()));
            let origin = Pair { x, y };
            offered.vent.draw(content, origin, VENT_STYLE)
        }
        Participation::Skipped => None,
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct InvalidRestore {
    phase: PhaseName,
    facing: VentFacing,
    at: SavedAt,
    row: Option<SavedRow>,
    hold: u16,
    repeat: Option<Times>,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum SavedAt {
    Fresh,
    Before,
    On,
    Settled,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum SavedRow {
    Visible(usize),
    Other(OtherRow),
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum OtherRow {
    Rest,
    Return,
    BeyondEnd,
}

impl SavedRow {
    fn index(self, program: &VentProgram) -> StepIndex {
        match self {
            Self::Visible(row) => visible_index(program, row),
            Self::Other(OtherRow::Rest) => rest_index(program),
            Self::Other(OtherRow::Return) => return_index(program),
            Self::Other(OtherRow::BeyondEnd) => StepIndex(program.rows().steps().len()),
        }
    }
}

fn rest_index(program: &VentProgram) -> StepIndex {
    let rest = program.rows().steps().iter().position(is_rest_show);
    StepIndex(rest.unwrap())
}

const fn is_rest_show(step: &Step<VentFamily>) -> bool {
    matches!(
        step,
        Step::Show {
            hold: VentHold::Rest,
            ..
        }
    )
}

fn return_index(program: &VentProgram) -> StepIndex {
    let back = program
        .rows()
        .steps()
        .iter()
        .position(|step| matches!(step, Step::Goto(_)));
    StepIndex(back.unwrap())
}

fn visible_index(program: &VentProgram, row: usize) -> StepIndex {
    let cursor = program.puff_cursor(row, Frames::ONE).unwrap();
    match cursor.at {
        At::On(index) => Some(index),
        At::Before(_) => None,
    }
    .expect("a visible row forms an on-show cursor")
}

impl InvalidRestore {
    fn restorable(&self, programs: &VentPrograms) -> Option<&Self> {
        if self.at == SavedAt::Fresh {
            self.fresh_restorable()
        } else {
            self.cursor_restorable(programs)
        }
    }

    fn fresh_restorable(&self) -> Option<&Self> {
        assert_eq!(self.row, None);
        assert_eq!(self.repeat, None);
        assert_ne!(self.phase, PhaseName::Puffing);
        assert_ne!(self.phase, PhaseName::Resting);
        u8::try_from(self.hold)
            .ok()
            .and_then(FirstPuffWait::new)
            .and(Some(self))
    }

    fn cursor_restorable(&self, programs: &VentPrograms) -> Option<&Self> {
        let index = self.row.unwrap().index(programs.for_facing(self.facing));
        let hold = Frames::new(self.hold)?;
        let cursor = Cursor {
            at: if self.at == SavedAt::Before {
                At::Before(index)
            } else {
                At::On(index)
            },
            hold,
            counter: self.repeat,
        };
        if self.at == SavedAt::Settled {
            let saved = toml::to_string(&cursor).unwrap();
            assert_eq!(toml::from_str::<Cursor>(&saved).unwrap(), cursor);
            assert_ne!(saved.find("On ="), None);
            toml::from_str::<Cursor>(&saved.replace("On =", "Settled ="))
                .ok()
                .and(Some(self))
        } else {
            match self.phase {
                PhaseName::Placed | PhaseName::Waiting => self.wait_cursor_accepted(cursor),
                PhaseName::Puffing | PhaseName::Resting => self.picture_accepted(programs, cursor),
            }
        }
    }

    fn wait_cursor_accepted(&self, cursor: Cursor) -> Option<&Self> {
        let phase = if self.phase == PhaseName::Placed {
            "Placed"
        } else {
            "AwaitingFirstPuff"
        };
        let active = toml::to_string(&VentPhase::Playing(cursor)).unwrap();
        assert_eq!(
            toml::from_str::<VentPhase>(&active).unwrap(),
            VentPhase::Playing(cursor)
        );
        let wait = format!("{phase} = {}", self.hold);
        assert_eq!(
            toml::from_str::<VentPhase>(&wait).err(),
            None,
            "valid wait cursor"
        );
        let saved = format!("{wait}\n{active}");
        toml::from_str::<VentPhase>(&saved).ok().and(Some(self))
    }

    fn picture_accepted(&self, programs: &VentPrograms, cursor: Cursor) -> Option<&Self> {
        let vent = Vent {
            facing: self.facing,
            position: point([120, 150]),
            phase: VentPhase::Playing(cursor),
        };
        let actors =
            StationActors::new(Vec::from([StationActor::Room(RoomActor::Vent(vent))])).unwrap();
        let saved: StationActors = toml::from_str(&toml::to_string(&actors).unwrap()).unwrap();
        if saved.can_restore_vents(programs) && self.is_pictured(programs, cursor) {
            Some(self)
        } else {
            None
        }
    }

    fn is_pictured(&self, programs: &VentPrograms, cursor: Cursor) -> bool {
        matches!(
            (self.phase, programs.for_facing(self.facing).picture(cursor)),
            (PhaseName::Puffing, Some(VentPicture::Puff { .. }))
                | (PhaseName::Resting, Some(VentPicture::Rest { .. }))
        )
    }
}

impl AuthoredShow {
    fn apply(&self, show: &mut VentShow) {
        assert_ne!((self.figure, self.hold), (None, None));
        *show = VentShow {
            figure: match self.figure {
                Some(figure) => figure,
                None => show.figure,
            },
            hold: match self.hold {
                Some(hold) => hold,
                None => show.hold,
            },
        };
    }
}

impl SteamProgramVector {
    pub(crate) fn check(&self) {
        self.assert_one_check();
        match &self.invalid {
            Some(invalid) => self.check_invalid(invalid),
            None => self.check_playback(
                self.before.as_ref().expect("playback names its before"),
                self.steps.as_ref().expect("playback names its steps"),
                self.restore_after
                    .as_ref()
                    .expect("playback names its restores"),
            ),
        }
    }

    fn assert_one_check(&self) {
        let either = "names playback or invalid restores";
        let id = &self.id;
        assert_ne!(
            self.before.is_some(),
            self.invalid.is_some(),
            "{id} {either}"
        );
        assert_eq!(self.steps.is_some(), self.before.is_some(), "{id} {either}");
        assert_eq!(
            self.restore_after.is_some(),
            self.before.is_some(),
            "{id} {either}"
        );
    }

    fn content(&self) -> VentContent {
        let mut shows = visible_vent_shows();
        for row in &self.authored {
            let show = row.row.checked_sub(1).unwrap();
            row.apply(
                shows[row.facing]
                    .get_mut(show)
                    .expect("an authored steam show"),
            );
        }
        VentContent {
            programs: VentPrograms::new(shows),
            figures: puff_figures(&self.figures),
        }
    }

    fn check_invalid(&self, invalid: &[InvalidRestore]) {
        let programs = self.content().programs;
        let admitted: Vec<&InvalidRestore> = invalid
            .iter()
            .filter_map(|row| row.restorable(&programs))
            .collect();
        assert_eq!(
            admitted,
            Vec::<&InvalidRestore>::new(),
            "{} admitted",
            self.id
        );
    }

    fn check_playback(&self, before: &SavedVent, steps: &[TurnRow], restores: &[usize]) {
        let content = &self.content();
        let mut room = Self::opening_room(before, steps, &content.programs);
        let mut checkpoints = restores.iter().copied().peekable();
        for (index, step) in steps.iter().enumerate() {
            room.receive_view(step);
            room.restore_at(checkpoints.next_if_eq(&index), &content.programs);
            assert_eq!(
                room.step(step, content),
                step.after,
                "{} turn {index}",
                self.id
            );
        }
        room.restore_at(checkpoints.next_if_eq(&steps.len()), &content.programs);
        assert_eq!(
            checkpoints.next(),
            None,
            "{} names a missing restore cut",
            self.id
        );
    }
    fn opening_room(before: &SavedVent, steps: &[TurnRow], programs: &VentPrograms) -> Room {
        let first_vent_slot = match before.placement() {
            VentPlacement::Shaft => 1,
            VentPlacement::Floor => 0,
        };
        let at = steps
            .iter()
            .find_map(|step| step.replacement.as_ref())
            .map(|replacement| replacement.slot)
            .unwrap_or(first_vent_slot);
        let slot = StationActors::slot(at).unwrap();
        let actors = before.roster(slot, programs);
        let rotation = Self::rotation(before, steps);
        Room {
            actors,
            station: StationProgress {
                stage: match before.placement() {
                    VentPlacement::Shaft => Stage::Escape,
                    VentPlacement::Floor => Stage::Calm,
                },
                ridley: RidleyOutcome::Undefeated,
            },
            at: slot,
            rotation,
            random: RandomNumber(0),
        }
    }

    fn rotation(before: &SavedVent, steps: &[TurnRow]) -> Option<ShaftRotation> {
        if before.placement() == VentPlacement::Floor {
            None
        } else {
            let identity = ShaftView {
                pivot: point(before.anchor),
                matrix: [256, 0, 0, 256],
            };
            let view = steps
                .iter()
                .find_map(|step| step.view.as_ref().map(ViewRow::view))
                .unwrap_or(identity);
            Some(ShaftRotation {
                mode: ShaftRotationMode::Turning,
                direction: TiltDirection::Forward,
                next: 0,
                hold: 0,
                view,
            })
        }
    }
}
