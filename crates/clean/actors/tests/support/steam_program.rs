use core::num::NonZeroU8;

use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::clock::{ActorClock, Participation};
use actors::passage_fade::FadeSteps;
use actors::population::TurnInputs;
use actors::population::contact::Her;
use actors::population::roster::{
    ActorsFrame, FrameStart, HeadActor, HerPresence, RoomActor, StationActor, StationActors,
    StationProgress,
};
use actors::population::rules::Rules;
use actors::population::stage::Stage;
use actors::shaft::lights::LightsInputs;
use actors::shaft::overlay::{OverlayTurn, ShaftOverlay, ShaftOverlayPhase, place_shaft_overlay};
use actors::shaft::picture::{DrawView, PreScrollView};
use actors::shaft::rotation::{ShaftRotation, ShaftRotationMode, TiltDirection};
use actors::shaft::{ActorPictures, ShaftDrawViews};
use actors::slots::Slot;
use actors::vent::program::{VentHold, VentPicture, VentProgram, VentPrograms, VentShow};
use actors::vent::puff::PuffFigure;
use actors::vent::puff::VentFacing;
use actors::vent::{
    FirstPuffWait, MountedVent, Vent, VentContent, VentDrawOffset, VentMount, VentPhase,
};
use actors::{
    ActorFamily, Population, PopulationEntry, PopulationFrame, PopulationScope,
    SupplementaryActors, answer_population, take_population_turn,
};
use render::budget::Rules as BudgetRules;
use render::sprite::{SpriteDrawRequest, SpriteFrameOrder, frame};
use serde::{Deserialize, Serialize};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use types::ceres_shaft::ShaftView;
use types::program::{At, Cursor, Frames, Step, StepIndex, Times};
use types::quake::ActorShake;
use types::{Pair, Px, Side};

use super::figure_vectors::{PuffRow, VENT_STYLE, drawn_point, puff_figures};
use super::population::{PALETTE_OWNERS, colour_sets};
use super::shaft::reference_overlay_program;
use super::source::Source;
use crate::support::population::VentPlacement;
use crate::vent_fixture::visible_vent_shows;
use crate::{Admission, ProgramAdvance};
use crate::{HerRow, HitRow, hit_row, point, ridley_content, stand_in_content};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SteamProgramVector {
    pub id: String,
    pub source: Source,
    pub entries: Vec<String>,
    before: Option<SavedVent>,
    #[serde(default)]
    authored: Vec<AuthoredShow>,
    #[serde(default)]
    figures: Vec<PuffRow>,
    restore_after: Option<Vec<usize>>,
    steps: Option<Vec<TurnRow>>,
    invalid: Option<Vec<InvalidRestore>>,
    tagged: Option<Vec<TaggedRestore>>,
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
    legacy_figure: Option<PuffFigure>,
    #[serde(default)]
    mounted: VentPlacement,
    clock: Option<u16>,
    offset: Option<[i32; 2]>,
}

impl SavedVent {
    fn phase(&self, program: &VentProgram) -> VentPhase {
        let wait = || FirstPuffWait::new(u8::try_from(self.hold.get()).unwrap()).unwrap();
        match (self.phase, self.row, self.legacy_figure) {
            (PhaseName::Placed, None, None) => VentPhase::Placed(wait()),
            (PhaseName::Waiting, None, None) => VentPhase::AwaitingFirstPuff(wait()),
            (PhaseName::Puffing, row, legacy) => {
                let selected = match (row, legacy) {
                    (Some(current), None) => current,
                    (None, Some(figure)) => usize::from(figure.get()),
                    _ => panic!("a visible restore names one row"),
                };
                VentPhase::Playing(program.puff_cursor(selected, self.hold).unwrap())
            }
            (PhaseName::Resting, None, None) => {
                VentPhase::Playing(program.rest_cursor(self.hold).unwrap())
            }
            _ => panic!("only a visible restore names a row"),
        }
    }

    fn roster(&self, at: Slot, programs: &VentPrograms) -> StationActors {
        let vent = Vent {
            facing: self.facing,
            position: point(self.anchor),
            phase: self.phase(&programs[self.facing]),
        }
        .restore(programs)
        .unwrap();
        let mut occupants = Vec::new();
        if self.mounted == VentPlacement::Shaft {
            let overlay = ShaftOverlay {
                phase: ShaftOverlayPhase::Hidden,
                picture: None,
                ..place_shaft_overlay(Stage::Escape, vent.position).overlay
            };
            occupants.push(StationActor::Head(Box::new(HeadActor::Overlay(overlay))));
        }
        while occupants.len() < at.index() {
            let doors = crate::door_fixture::reference();
            let door = actors::door::CeresDoor::place(
                actors::door::DoorVariant::DoorLeft,
                vent.position,
                Stage::Escape,
                &doors,
            )
            .door;
            occupants.push(StationActor::Room(RoomActor::Door(door)));
        }
        let actor = match (
            self.mounted == VentPlacement::Shaft,
            self.clock,
            self.offset,
        ) {
            (true, Some(count), Some([x, y])) => RoomActor::MountedVent(MountedVent {
                vent,
                offset: VentDrawOffset(Pair { x, y }),
                clock: ActorClock { count, shake: 0 },
            }),
            (false, None, None) => RoomActor::Vent(vent),
            _ => panic!("a mounted restore names its clock and offset"),
        };
        occupants.push(StationActor::Room(actor));
        StationActors::new(occupants).unwrap()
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

#[derive(Deserialize)]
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

impl Observed {
    fn new(actor: &RoomActor, programs: &VentPrograms, participation: Opportunity) -> Self {
        let (vent, clock, offset) = match actor {
            RoomActor::Vent(vent) => (vent, None, None),
            RoomActor::MountedVent(mounted) => {
                let Pair { x, y } = mounted.offset.0;
                (&mounted.vent, Some(mounted.clock.count), Some([x, y]))
            }
            RoomActor::Door(_) => panic!("the slot holds a vent"),
        };
        let (phase, hold, row, figure) = match vent.phase {
            VentPhase::Placed(wait) => (PhaseName::Placed, u16::from(wait.runs()), None, None),
            VentPhase::AwaitingFirstPuff(wait) => {
                (PhaseName::Waiting, u16::from(wait.runs()), None, None)
            }
            VentPhase::Playing(cursor) => match programs[vent.facing].picture(cursor).unwrap() {
                VentPicture::Puff { row, figure, hold } => {
                    (PhaseName::Puffing, hold.get(), Some(row), Some(figure))
                }
                VentPicture::Rest { hold } => (PhaseName::Resting, hold.get(), None, None),
            },
        };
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
        assert!(core::ptr::eq(
            request.figure,
            content.figures.puff(vent.facing, figure)
        ));
        self.draw_figure = Some(figure);
        self.draw_origin = Some([request.place.x, request.place.y]);
        let picture = frame(
            BudgetRules::REFERENCE,
            &SpriteFrameOrder::only(request.layer),
            &[request],
        );
        self.draw_piece = match picture.writes.as_slice() {
            [] => None,
            [piece] => Some(drawn_point(piece)),
            _ => panic!("a test figure has at most one piece"),
        };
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

impl Room {
    fn vent(&self) -> &RoomActor {
        let Some(StationActor::Room(actor)) = self.actors.get(self.at) else {
            panic!("the vent occupies its station slot");
        };
        actor
    }

    fn receive_view(&mut self, step: &TurnRow) {
        if step.advance != Some(ProgramAdvance::Skipped)
            && let Some(view) = &step.view
        {
            self.rotation.as_mut().expect("the shaft is turning").view = view.view();
        }
    }

    fn restore_checkpoint(&mut self, checkpoint: Option<usize>, programs: &VentPrograms) {
        if checkpoint.is_none() {
            return;
        }
        let before = Checkpoint {
            actors: self.actors.clone(),
            station: self.station,
            rotation: self.rotation,
            random: self.random,
        };
        let saved: Checkpoint = toml::from_str(&toml::to_string(&before).unwrap()).unwrap();
        assert!(
            saved
                .actors
                .accepts_shaft(saved.station.stage, saved.rotation.as_ref())
        );
        assert!(saved.actors.vents_admitted(programs));
        assert!(saved.actors.overlay_admitted(&reference_overlay_program()));
        assert!(
            saved
                .actors
                .doors_admitted(&crate::door_fixture::reference())
        );
        assert_eq!(saved, before);
        self.actors = saved.actors;
        self.station = saved.station;
        self.rotation = saved.rotation;
        self.random = saved.random;
    }

    fn replace(&mut self, replacement: &Replacement) {
        assert_eq!(self.at.ordinal(), replacement.slot);
        assert!(matches!(self.vent(), RoomActor::MountedVent(_)));
        let place = point(replacement.anchor);
        let entries = [
            ActorFamily::Door(Side::Left),
            ActorFamily::Door(Side::Right),
            ActorFamily::Vent(VentMount::Facing(replacement.facing)),
        ]
        .into_iter()
        .map(|family| PopulationEntry { family, place })
        .collect();
        let incoming = RandomNumber(replacement.random);
        let population = Population {
            entries,
            random: incoming,
        };
        let (placed, reply) = answer_population(
            &population,
            self.station,
            &colour_sets(),
            &crate::door_fixture::reference(),
        )
        .unwrap();
        assert_eq!(reply.draws, 1);
        let mut random = RandomSequence { number: incoming };
        for _ in 0..reply.draws {
            let _ = advance_random(&mut random);
        }
        self.random = random.number;
        self.actors.leave();
        assert!(self.actors.get(self.at).is_none());
        self.station = self.actors.arrive(placed.actors, None, placed.station);
        self.rotation = None;
        let RoomActor::Vent(vent) = self.vent() else {
            panic!("a fresh unmounted vent occupies the old slot");
        };
        assert_eq!((vent.facing, vent.position), (replacement.facing, place));
        assert!(self.actors.mounted_vents().next().is_none());
    }

    fn step(&mut self, row: &TurnRow, content: &VentContent) -> Observed {
        if let Some(replacement) = &row.replacement {
            assert!(
                row.camera.is_none()
                    && row.advance.is_none()
                    && row.steam_rest.is_none()
                    && row.her.is_none()
                    && row.view.is_none()
            );
            self.replace(replacement);
            let mut observed = Observed::new(self.vent(), &content.programs, Opportunity::Placed);
            observed.random = Some(self.random.0);
            return observed;
        }
        let camera = point(row.camera.unwrap());
        if row.advance == Some(ProgramAdvance::Skipped) {
            return Observed::new(self.vent(), &content.programs, Opportunity::Held);
        }
        self.offer(row, camera, content)
    }

    fn offer(&mut self, row: &TurnRow, camera: Pair<Px>, content: &VentContent) -> Observed {
        let her = row.her.as_ref().map(|her| Her {
            position: point(her.position),
            body: point(her.body),
            protection: her.protection,
        });
        let her_position = her.map(|player| player.position);
        let start = FrameStart {
            her: her_position.unwrap_or(camera),
            presence: HerPresence::InTheRoom,
            progress: self.station,
            shake_frames_left: 0,
            random: self.random.0,
        };
        let mut rules = Rules::default();
        if let Some(rest) = row.steam_rest {
            rules.steam_rest = rest;
        }
        let inputs = TurnInputs {
            ridley: None,
            ridley_content: &ridley_content(&stand_in_content()),
            door_program: &crate::door_fixture::reference(),
            vent_content: content,
            overlay_program: &reference_overlay_program(),
            owners: PALETTE_OWNERS,
            warning: None,
            lights: self.actors.overlay().map(|_| LightsInputs {
                finished_frames: 0,
                fade_steps_taken: FadeSteps::NONE,
                stage: self.station.stage,
            }),
            camera,
            contact: her,
            view: self.rotation.as_ref().map(|rotation| rotation.view),
            drawn: self.random.0,
        };
        let PopulationFrame {
            actors,
            station,
            overlay,
            ..
        } = take_population_turn(
            (&self.actors, &SupplementaryActors::empty()),
            (&start, PopulationScope::Room),
            inputs,
            &rules,
        )
        .unwrap();
        self.actors = actors;
        self.station = station.progress;
        assert_eq!(station.random, self.random.0);
        let turn = station
            .turns
            .iter()
            .find(|turn| turn.at == self.at)
            .unwrap();
        let (vent, participation) = match *self.vent() {
            RoomActor::Vent(vent) => (
                vent,
                if vent.in_view(camera) {
                    Participation::Ran
                } else {
                    Participation::Skipped
                },
            ),
            RoomActor::MountedVent(mounted) => (
                mounted.vent,
                turn.vent().unwrap().mounted().unwrap().participation(),
            ),
            RoomActor::Door(_) => panic!("the slot holds a vent"),
        };
        let mut observed = Observed::new(
            self.vent(),
            &content.programs,
            match participation {
                Participation::Ran => Opportunity::Ran,
                Participation::Skipped => Opportunity::Skipped,
            },
        );
        observed.hit = station.steam_hit(&self.actors).map(hit_row);
        if let Some(request) =
            self.draw((&station, overlay), (camera, vent, participation), content)
        {
            observed.add_draw(request, &vent, content);
        }
        observed
    }

    fn draw<'content>(
        &mut self,
        (station, overlay): (&ActorsFrame, Option<OverlayTurn>),
        (camera, vent, participation): (Pair<Px>, Vent, Participation),
        content: &'content VentContent,
    ) -> Option<SpriteDrawRequest<'content>> {
        if let Some(shown) = overlay {
            let views = ShaftDrawViews {
                before: PreScrollView(camera.into()),
                draw: DrawView(point([0, 0]).into()),
                refresh: ActorShake::Unasked,
            };
            let pictures = ActorPictures::resolve(
                &mut self.actors,
                (shown, 0),
                &station.turns,
                (views, (content, |_| VENT_STYLE)),
            )
            .unwrap();
            pictures
                .vents
                .into_iter()
                .find(|(at, _)| *at == self.at)
                .map(|(_, request)| request)
        } else if participation == Participation::Ran {
            let [x, y] =
                crate::point_row(vent.position).map(|axis| i16::from_le_bytes(axis.to_le_bytes()));
            let origin = Pair { x, y };
            vent.draw(content, origin, VENT_STYLE)
        } else {
            None
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaggedRestore {
    phase: PhaseName,
    facing: VentFacing,
    program: VentFacing,
    row: usize,
    hold: Frames,
    admitted: Admission,
    figure: Option<PuffFigure>,
}

impl TaggedRestore {
    fn check(&self, programs: &VentPrograms) {
        assert_eq!(self.phase, PhaseName::Puffing);
        let cursor = programs[self.program]
            .puff_cursor(self.row, self.hold)
            .unwrap();
        let admitted = programs.restore_cursor(self.facing, self.program, cursor);
        assert_eq!(
            admitted.is_some(),
            self.admitted == Admission::Admitted,
            "{self:?}"
        );
        let selected = admitted.map(|admitted_cursor| {
            let vent = Vent {
                facing: self.facing,
                position: point([120, 150]),
                phase: VentPhase::Playing(admitted_cursor),
            };
            vent.shown_puff_figure(programs).unwrap()
        });
        assert_eq!(selected, self.figure, "{self:?}");
    }
}

#[derive(Deserialize)]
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

#[derive(Clone, Copy, Deserialize, Debug)]
#[serde(untagged)]
enum SavedRow {
    Visible(usize),
    Other(OtherRow),
}

#[derive(Clone, Copy, Deserialize, Debug)]
enum OtherRow {
    Rest,
    Return,
    BeyondEnd,
}

impl SavedRow {
    fn index(self, program: &VentProgram) -> StepIndex {
        let rows = &program.rows().0;
        let index = match self {
            Self::Visible(row) => return visible_index(program, row),
            Self::Other(OtherRow::Rest) => rows
                .iter()
                .position(|step| {
                    matches!(
                        step,
                        Step::Show {
                            hold: VentHold::Rest,
                            ..
                        }
                    )
                })
                .unwrap(),
            Self::Other(OtherRow::Return) => rows
                .iter()
                .position(|step| matches!(step, Step::Goto(_)))
                .unwrap(),
            Self::Other(OtherRow::BeyondEnd) => rows.len(),
        };
        StepIndex(index)
    }
}

fn visible_index(program: &VentProgram, row: usize) -> StepIndex {
    let cursor = program.puff_cursor(row, Frames::ONE).unwrap();
    let At::On(index) = cursor.at else {
        panic!("a visible row forms an on-show cursor");
    };
    index
}

impl InvalidRestore {
    fn accepts(&self, programs: &VentPrograms) -> bool {
        if self.at == SavedAt::Fresh {
            assert!(self.row.is_none() && self.repeat.is_none());
            assert!(matches!(self.phase, PhaseName::Placed | PhaseName::Waiting));
            return u8::try_from(self.hold)
                .ok()
                .and_then(FirstPuffWait::new)
                .is_some();
        }
        let index = self.row.unwrap().index(&programs[self.facing]);
        let Some(hold) = Frames::new(self.hold) else {
            return false;
        };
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
            assert!(saved.contains("On ="));
            return toml::from_str::<Cursor>(&saved.replace("On =", "Settled =")).is_ok();
        }
        match self.phase {
            PhaseName::Placed | PhaseName::Waiting => self.accepts_first_wait_with_cursor(cursor),
            PhaseName::Puffing | PhaseName::Resting => self.accepts_picture(programs, cursor),
        }
    }

    fn accepts_first_wait_with_cursor(&self, cursor: Cursor) -> bool {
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
        assert!(toml::from_str::<VentPhase>(&wait).is_ok());
        let saved = format!("{wait}\n{active}");
        toml::from_str::<VentPhase>(&saved).is_ok()
    }

    fn accepts_picture(&self, programs: &VentPrograms, cursor: Cursor) -> bool {
        let vent = Vent {
            facing: self.facing,
            position: point([120, 150]),
            phase: VentPhase::Playing(cursor),
        };
        let actors = StationActors::new(vec![StationActor::Room(RoomActor::Vent(vent))]).unwrap();
        let saved: StationActors = toml::from_str(&toml::to_string(&actors).unwrap()).unwrap();
        saved.vents_admitted(programs)
            && matches!(
                (self.phase, programs[self.facing].picture(cursor)),
                (PhaseName::Puffing, Some(VentPicture::Puff { .. }))
                    | (PhaseName::Resting, Some(VentPicture::Rest { .. }))
            )
    }
}

impl AuthoredShow {
    fn apply(&self, show: &mut VentShow) {
        assert!(self.figure.is_some() || self.hold.is_some());
        show.figure = self.figure.unwrap_or(show.figure);
        show.hold = self.hold.unwrap_or(show.hold);
    }
}

fn check_tagged(tagged: &[TaggedRestore], programs: &VentPrograms) {
    for row in tagged {
        row.check(programs);
    }
}

impl SteamProgramVector {
    pub(crate) fn check(&self) {
        let mut shows = visible_vent_shows();
        for row in &self.authored {
            row.apply(&mut shows[row.facing][row.row.checked_sub(1).unwrap()]);
        }
        let content = VentContent {
            programs: VentPrograms::new(shows),
            figures: puff_figures(&self.figures),
        };
        match (
            &self.before,
            &self.steps,
            &self.restore_after,
            &self.invalid,
            &self.tagged,
        ) {
            (Some(before), Some(steps), Some(restores), None, None) => {
                self.check_playback(before, (steps, restores), &content);
            }
            (None, None, None, Some(invalid), None) => {
                self.check_invalid(invalid, &content.programs);
            }
            (None, None, None, None, Some(tagged)) => check_tagged(tagged, &content.programs),
            _ => panic!(
                "{} names playback, tagged restores or invalid restores",
                self.id
            ),
        }
    }

    fn check_invalid(&self, invalid: &[InvalidRestore], programs: &VentPrograms) {
        for row in invalid {
            assert!(
                !row.accepts(programs),
                "{} admitted {:?} {:?} {:?}",
                self.id,
                row.phase,
                row.at,
                row.row
            );
        }
    }

    fn check_playback(
        &self,
        before: &SavedVent,
        (steps, restores): (&[TurnRow], &[usize]),
        content: &VentContent,
    ) {
        let first_vent_slot = u8::from(before.mounted == VentPlacement::Shaft);
        let at = steps
            .iter()
            .find_map(|step| {
                step.replacement
                    .as_ref()
                    .map(|replacement| replacement.slot)
            })
            .unwrap_or(first_vent_slot);
        let slot = StationActors::slot(at).unwrap();
        let actors = before.roster(slot, &content.programs);
        let rotation = Self::rotation(before, steps);
        let mut room = Room {
            actors,
            station: StationProgress {
                stage: if before.mounted == VentPlacement::Shaft {
                    Stage::Escape
                } else {
                    Stage::Calm
                },
                ridley: RidleyOutcome::Undefeated,
            },
            at: slot,
            rotation,
            random: RandomNumber(0),
        };
        let mut checkpoints = restores.iter().copied().peekable();
        for (index, step) in steps.iter().enumerate() {
            room.receive_view(step);
            room.restore_checkpoint(checkpoints.next_if_eq(&index), &content.programs);
            assert_eq!(
                room.step(step, content),
                step.after,
                "{} turn {index}",
                self.id
            );
        }
        room.restore_checkpoint(checkpoints.next_if_eq(&steps.len()), &content.programs);
        assert!(
            checkpoints.next().is_none(),
            "{} names a missing restore cut",
            self.id
        );
    }
    fn rotation(before: &SavedVent, steps: &[TurnRow]) -> Option<ShaftRotation> {
        if before.mounted == VentPlacement::Floor {
            return None;
        }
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
