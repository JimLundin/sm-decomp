use core::num::Wrapping;

use actors::population::rules::Rules;
use actors::shaft::look::AlternatingLook;
use actors::shaft::pad::wait::PadWait;
use actors::shaft::pad::{Cover, Pad, PadAndCover, PadProgram};
use serde::{Deserialize, Serialize};
use types::program::clip;
use types::program::{At, Cursor, Frames, Step, StepIndex, Times};
use types::{Fixed, Parts};

use super::source::Source;
use crate::pad_fixture::{PadShow, REFERENCE_SHOWS};
use crate::{DrawnRow, drawn_row, point, point_row};
use crate::{PadHold, ProgramAdvance};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum PadRelease {
    #[default]
    Held,
    Released,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PadProgramVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    authored: Vec<AuthoredShow>,
    #[serde(default)]
    rules: PadRulesRow,
    before: Option<AssemblyRow>,
    restore_after: Option<Vec<usize>>,
    steps: Option<Vec<TurnRow>>,
    invalid: Option<Vec<InvalidRestore>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredShow {
    row: usize,
    look: Option<AlternatingLook>,
    hold: Option<Frames>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PadRulesRow {
    wait: Option<PadWait>,
    floor: Option<u16>,
}

impl PadRulesRow {
    fn rules(&self) -> Rules {
        let reference = Rules::default();
        Rules {
            pad_wait: match self.wait {
                Some(wait) => wait,
                None => reference.pad_wait,
            },
            floor: match self.floor {
                Some(floor) => Wrapping(floor),
                None => reference.floor,
            },
            ..reference
        }
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct AssemblyRow {
    her_y: u16,
    #[serde(default)]
    her_fraction: u16,
    held: PadHold,
    pad: Option<SavedPad>,
    cover: Option<[u16; 2]>,
    #[serde(default)]
    released: PadRelease,
    drawn: Option<DrawnRow>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedPad {
    wait: PadWait,
    position: [u16; 2],
    row: Option<usize>,
    remaining: Option<Frames>,
    look: Option<AlternatingLook>,
}

impl SavedPad {
    pub(crate) fn restore(&self, program: &PadProgram) -> Pad {
        let cursor = match (self.row, self.remaining) {
            (Some(row), Some(hold)) => Some(Cursor {
                at: At::On(show_index(row)),
                hold,
                counter: None,
            }),
            (None, None) => Some(clip::START),
            _ => None,
        }
        .expect("an active pad needs both a row and a remaining hold");
        assert_eq!(
            Some(cursor).filter(|&saved| program.can_admit(saved)),
            Some(cursor)
        );
        let pad = Pad {
            wait: self.wait,
            position: point(self.position),
            cursor,
        };
        if let Some(look) = self.look {
            assert_eq!(pad.figure(program).map(|figure| figure.look), Some(look));
        }
        pad
    }

    pub(crate) fn observed(pad: Pad, program: &PadProgram) -> Self {
        let row = match pad.cursor.at {
            At::Before(_) => {
                assert_eq!(pad.cursor, clip::START);
                None
            }
            At::On(index) => {
                let StepIndex(row) = index.next();
                Some(row)
            }
        };
        let remaining = match pad.cursor.at {
            At::Before(_) => None,
            At::On(_) => Some(pad.cursor.hold),
        };
        Self {
            wait: pad.wait,
            position: point_row(pad.position),
            row,
            remaining,
            look: pad.figure(program).map(|figure| figure.look),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnRow {
    arrival: Option<[u16; 2]>,
    advance: Option<ProgramAdvance>,
    her_y: Option<u16>,
    after: AssemblyRow,
}

struct Shaft {
    assembly: PadAndCover,
    her_y: Fixed,
}

impl Shaft {
    fn before(row: &AssemblyRow, program: &PadProgram) -> Self {
        let assembly = PadAndCover {
            pad: row.pad.as_ref().map(|pad| pad.restore(program)),
            cover: row.cover.map(|position| Cover {
                position: point(position),
            }),
        };
        assert_eq!(assembly.is_holding_her(), row.held == PadHold::Holds);
        assert_eq!(row.drawn, None);
        assert_eq!(row.released, PadRelease::Held);
        Self {
            assembly,
            her_y: types::fixed(Wrapping(row.her_y), row.her_fraction),
        }
    }

    fn restore(&mut self, checkpoint: Option<usize>, program: &PadProgram) {
        if checkpoint.is_some() {
            let restored: PadAndCover =
                toml::from_str(&toml::to_string(&self.assembly).unwrap()).unwrap();
            assert_eq!(
                Some(restored).filter(|assembly| assembly.is_admitted_by(program)),
                Some(restored)
            );
            assert_eq!(restored, self.assembly);
            self.assembly = restored;
        }
    }

    fn turn(&mut self, row: &TurnRow, rules: &Rules, program: &PadProgram) -> AssemblyRow {
        let was_held = pad_hold(&self.assembly);
        let drawn = self.offer(row, rules, program);
        let held = pad_hold(&self.assembly);
        let Wrapping(her_y) = self.her_y.pixel();
        assert_eq!(
            Some(self.assembly).filter(|assembly| assembly.is_admitted_by(program)),
            Some(self.assembly)
        );
        AssemblyRow {
            her_y,
            her_fraction: self.her_y.sub(),
            held,
            pad: self
                .assembly
                .pad
                .map(|pad| SavedPad::observed(pad, program)),
            cover: self.assembly.cover.map(|cover| point_row(cover.position)),
            released: if was_held == PadHold::Holds && held == PadHold::Free {
                PadRelease::Released
            } else {
                PadRelease::Held
            },
            drawn,
        }
    }

    fn offer(&mut self, row: &TurnRow, rules: &Rules, program: &PadProgram) -> Option<DrawnRow> {
        match row.arrival {
            Some(arrival) => {
                self.arrive(row, arrival, rules);
                None
            }
            None => self.advance(row, rules, program),
        }
    }

    fn arrive(&mut self, row: &TurnRow, arrival: [u16; 2], rules: &Rules) {
        assert_eq!(row.advance, None);
        assert_eq!(row.her_y, None);
        let step = PadAndCover::arrival(point(arrival), rules);
        assert_eq!(drawn_row(step.figures), DrawnRow::default());
        self.assembly = step.pad_and_cover;
        self.her_y = step.her_y;
    }

    fn advance(&mut self, row: &TurnRow, rules: &Rules, program: &PadProgram) -> Option<DrawnRow> {
        if let Some(y) = row.her_y {
            self.her_y = types::fixed(Wrapping(y), self.her_y.sub());
        }
        if row.advance == Some(ProgramAdvance::Skipped) {
            None
        } else {
            Some(self.run(rules, program))
        }
    }

    fn run(&mut self, rules: &Rules, program: &PadProgram) -> DrawnRow {
        let step = self.assembly.run(self.her_y, rules, program);
        self.assembly = step.pad_and_cover;
        self.her_y = step.her_y;
        drawn_row(step.figures)
    }
}

#[derive(Serialize)]
struct PadlessCursor {
    cursor: Cursor,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct InvalidRestore {
    form: SavedForm,
    at: Option<SavedAt>,
    row: Option<SavedRow>,
    remaining: Option<u16>,
    repeat: Option<Times>,
    wait: Option<u16>,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum SavedForm {
    Fresh,
    On,
    Settled,
    Absent,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum SavedAt {
    Before,
    On,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum SavedRow {
    Show(usize),
    Control(ControlRow),
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum ControlRow {
    Return,
    BeyondEnd,
}

impl SavedRow {
    fn index(self, program: &PadProgram) -> StepIndex {
        match self {
            Self::Show(row) => show_index(row),
            Self::Control(ControlRow::Return) => StepIndex(
                program
                    .rows()
                    .steps()
                    .iter()
                    .position(|step| matches!(step, Step::Goto(_)))
                    .unwrap(),
            ),
            Self::Control(ControlRow::BeyondEnd) => StepIndex(program.rows().steps().len()),
        }
    }
}

impl InvalidRestore {
    fn cursor(&self, program: &PadProgram) -> Option<Cursor> {
        match self.row {
            None => {
                assert_eq!(self.form, SavedForm::Fresh);
                assert_eq!(self.at, None);
                assert_eq!(self.remaining, None);
                assert_eq!(self.repeat, None);
                Some(clip::START)
            }
            Some(row) => self.row_cursor(row, program),
        }
    }

    fn row_cursor(&self, row: SavedRow, program: &PadProgram) -> Option<Cursor> {
        let index = row.index(program);
        let at = match self.at.unwrap_or(SavedAt::On) {
            SavedAt::Before => At::Before(index),
            SavedAt::On => At::On(index),
        };
        let hold = Frames::new(self.remaining.unwrap_or(1))?;
        Some(Cursor {
            at,
            hold,
            counter: self.repeat,
        })
    }

    fn admitted_as(&self, active: &PadAndCover, program: &PadProgram) -> Option<&Self> {
        if active.is_admitted_by(program) {
            Some(self)
        } else {
            None
        }
    }

    fn restorable(&self, program: &PadProgram) -> Option<&Self> {
        let cursor = self.cursor(program)?;
        let wait = PadWait::new(self.wait.unwrap_or(0))?;
        let active = PadAndCover {
            pad: Some(Pad {
                wait,
                position: point([10, 28]),
                cursor,
            }),
            cover: None,
        };
        match self.form {
            SavedForm::Fresh | SavedForm::On => self.admitted_as(&active, program),
            SavedForm::Settled => {
                let saved = toml::to_string(&active).unwrap();
                assert_eq!(toml::from_str::<PadAndCover>(&saved).unwrap(), active);
                assert_ne!(saved.find("On ="), None);
                toml::from_str::<PadAndCover>(&saved.replace("On =", "Settled ="))
                    .ok()
                    .and(Some(self))
            }
            SavedForm::Absent => {
                let saved = toml::to_string(&PadlessCursor { cursor }).unwrap();
                toml::from_str::<PadAndCover>(&saved).ok().and(Some(self))
            }
        }
    }
}

impl PadShow {
    fn apply(&mut self, authored: &AuthoredShow) {
        self.look = match authored.look {
            Some(look) => look,
            None => self.look,
        };
        self.hold = match authored.hold {
            Some(hold) => hold,
            None => self.hold,
        };
    }
}

fn show_index(row: usize) -> StepIndex {
    StepIndex(row.checked_sub(1).expect("show rows start at one"))
}

impl PadProgramVector {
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
        let either = "names either playback or invalid restores";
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

    fn check_invalid(&self, invalid: &[InvalidRestore]) {
        let program = self.program();
        let admitted: Vec<&InvalidRestore> = invalid
            .iter()
            .filter_map(|row| row.restorable(&program))
            .collect();
        assert_eq!(
            admitted,
            Vec::<&InvalidRestore>::new(),
            "{} admitted",
            self.id
        );
    }

    fn program(&self) -> PadProgram {
        let mut shows = REFERENCE_SHOWS;
        for authored in &self.authored {
            assert_ne!((authored.look, authored.hold), (None, None));
            let StepIndex(row) = show_index(authored.row);
            shows
                .get_mut(row)
                .expect("an authored show row exists")
                .apply(authored);
        }
        let [first, second] = shows;
        first.program([second])
    }

    fn check_playback(&self, before: &AssemblyRow, steps: &[TurnRow], restores: &[usize]) {
        let program = &self.program();
        let mut shaft = Shaft::before(before, program);
        let rules = self.rules.rules();
        let mut pending_restores = restores.iter().copied().peekable();
        for (index, step) in steps.iter().enumerate() {
            shaft.restore(pending_restores.next_if_eq(&index), program);
            assert_eq!(
                shaft.turn(step, &rules, program),
                step.after,
                "{} turn {index}",
                self.id
            );
        }
        shaft.restore(pending_restores.next_if_eq(&steps.len()), program);
        assert_eq!(
            pending_restores.next(),
            None,
            "{} names a missing restore cut",
            self.id
        );
    }
}

fn assert_refused_projection(hold: Frames, counter: Option<Times>) {
    let program = PadShow {
        look: AlternatingLook::First,
        hold: Frames::ONE,
    }
    .program([]);
    let pad = Pad {
        wait: PadWait::OVER,
        position: point([10, 28]),
        cursor: Cursor {
            at: At::On(show_index(1)),
            hold,
            counter,
        },
    };
    assert_eq!(
        Some(pad.cursor).filter(|&cursor| program.can_admit(cursor)),
        None
    );
    assert_eq!(pad.figure(&program), None);
}

#[test]
fn does_not_project_an_overlong_pad_show() {
    assert_refused_projection(Frames::of::<2>(), None);
}

#[test]
fn does_not_project_a_pad_show_with_a_repeat_count() {
    assert_refused_projection(Frames::ONE, Some(Times::new(1).unwrap()));
}

fn pad_hold(assembly: &PadAndCover) -> PadHold {
    if assembly.is_holding_her() {
        PadHold::Holds
    } else {
        PadHold::Free
    }
}
