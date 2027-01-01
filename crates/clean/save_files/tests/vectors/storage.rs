use super::{Action, SlotLabel, Vector, loaded};
use enum_map::EnumMap;
use save_files::{
    Cartridge, CheckValue, ChoiceProgress, ChoiceStage, Completion, Destination, FlightFrame,
    FrameOfWork, Gear, LiveRun, MoveDirection, PendingAction, PlayerProfile, Refusal,
    RetainedCheck, RunSnapshot, SaveCut, SaveFiles, SaveFilesState, SaveWork, SlotRecord,
    StorageRules, Stored, StoredArea, StoredRun, UnnamedParts, WorkingRun, WriteStage,
};
use save_files::{MapContribution, RestartPoint, RetainedWords, SaveFrameEnd};
use serde::Deserialize;
use std::collections::BTreeSet;
use types::Set;
use types::file_select::Slot;
use types::options::Settings;
use types::save_files::Control;
use types::save_files::{Binding, ExploredCells, OpaqueValue};
use types::supplies::ReserveMode;
use types::supplies::Stock;
use types::{Area, ControllerButton, StationId};
use vector_file::NonEmpty;

macro_rules! kinds {
 ($($name:ident { $($item:ident),+ })+) => {$(
 #[derive(Clone,Copy,Debug,Deserialize,PartialEq,Eq,PartialOrd,Ord)]
 enum $name { $($item),+ }
 )+};
}
kinds! {
 Save { Arrival,Escape }
 Copies { Primary,Mirror,Both,Broken }
 Start { Supply,Reload,Keep,Reread }
 ResultKind { Saved,Cleared,Fresh }
 Mark { Completed,Incomplete,Other }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Group {
    storage: Grid,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grid {
    slot: NonEmpty<SlotLabel>,
    save: NonEmpty<Save>,
    copy: NonEmpty<Copies>,
    mark: Mark,
    trial: NonEmpty<Trial>,
}
#[derive(Deserialize, Debug, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Trial {
    start: Start,
    spare: Option<u16>,
    energy: Option<u16>,
    items: Option<u16>,
    earlier: Option<u8>,
    retained: Option<u16>,
    edit: Option<u8>,
    omitted: Option<u8>,
    class: u16,
    result: ResultKind,
}
#[derive(Debug, Clone, Copy)]
struct Case {
    slot: SlotLabel,
    save: Save,
    copy: Copies,
    mark: Mark,
    t: Trial,
}
impl Grid {
    fn trials(&self, slot: SlotLabel, save: Save) -> impl Iterator<Item = Case> + '_ {
        self.copy.iter().flat_map(move |&copy| {
            self.trial.iter().map(move |&t| Case {
                slot,
                save,
                copy,
                mark: self.mark,
                t,
            })
        })
    }
}
impl Group {
    fn cases(&self) -> impl Iterator<Item = Case> + '_ {
        let g = &self.storage;
        g.slot
            .iter()
            .flat_map(move |&slot| g.save.iter().flat_map(move |&save| g.trials(slot, save)))
    }
    pub(crate) fn run(&self) {
        for c in self.cases() {
            c.exercise();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Input {
    start: Start,
    spare: Option<u16>,
    energy: Option<u16>,
    items: Option<u16>,
    earlier: Option<u8>,
    retained: Option<u16>,
    edit: Option<u8>,
    omitted: Option<u8>,
}
impl Trial {
    fn input(self) -> Input {
        let Self {
            start,
            spare,
            energy,
            items,
            earlier,
            retained,
            edit,
            omitted,
            ..
        } = self;
        Input {
            start,
            spare,
            energy,
            items,
            earlier,
            retained,
            edit,
            omitted,
        }
    }
}
const SUPPLY: Input = Input {
    start: Start::Supply,
    spare: None,
    energy: None,
    items: None,
    earlier: None,
    retained: None,
    edit: None,
    omitted: None,
};
fn supplied(spare: u16) -> Input {
    Input {
        spare: Some(spare),
        ..SUPPLY
    }
}
fn retained_inputs() -> BTreeSet<Input> {
    (86..=88)
        .flat_map(|spare| {
            (57..=59).map(move |energy| Input {
                energy: Some(energy),
                ..supplied(spare)
            })
        })
        .collect()
}
fn collision() -> Input {
    Input {
        energy: Some(58),
        items: Some(18),
        ..supplied(86)
    }
}
fn history_inputs() -> BTreeSet<Input> {
    [
        collision(),
        Input {
            energy: Some(58),
            ..supplied(86)
        },
        Input {
            retained: Some(1),
            ..supplied(86)
        },
        Input {
            omitted: Some(6),
            ..supplied(86)
        },
        Input {
            earlier: Some(2),
            ..supplied(82)
        },
        Input {
            earlier: Some(2),
            ..supplied(83)
        },
        Input {
            earlier: Some(2),
            edit: Some(9),
            ..supplied(94)
        },
        Input {
            earlier: Some(2),
            edit: Some(9),
            ..supplied(95)
        },
    ]
    .into()
}
fn reload_inputs() -> BTreeSet<Input> {
    let first = Input {
        start: Start::Reload,
        earlier: Some(1),
        retained: Some(1),
        edit: Some(9),
        ..supplied(95)
    };
    [
        first,
        Input {
            earlier: Some(2),
            retained: Some(0),
            ..first
        },
    ]
    .into()
}
fn returns(spare: Option<u16>) -> BTreeSet<Input> {
    [Start::Keep, Start::Reread]
        .map(|start| Input {
            start,
            earlier: Some(1),
            spare,
            ..SUPPLY
        })
        .into()
}
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Coverage {
    slots: BTreeSet<SlotLabel>,
    copies: BTreeSet<Copies>,
    mark: Mark,
    inputs: BTreeSet<Input>,
}
fn independent(mark: Mark, inputs: BTreeSet<Input>) -> Coverage {
    Coverage {
        slots: [SlotLabel::A, SlotLabel::B, SlotLabel::C].into(),
        copies: [Copies::Primary, Copies::Mirror].into(),
        mark,
        inputs,
    }
}
fn required() -> BTreeSet<Coverage> {
    [
        independent(Mark::Incomplete, retained_inputs()),
        Coverage {
            slots: [SlotLabel::B].into(),
            copies: [Copies::Mirror].into(),
            mark: Mark::Incomplete,
            inputs: [collision()].into(),
        },
        independent(Mark::Completed, [86, 0, 402].map(supplied).into()),
        Coverage {
            copies: [Copies::Both, Copies::Broken].into(),
            ..independent(Mark::Completed, [SUPPLY].into())
        },
        independent(Mark::Other, history_inputs()),
        independent(Mark::Incomplete, reload_inputs()),
        independent(Mark::Incomplete, returns(Some(82))),
        Coverage {
            copies: [Copies::Both].into(),
            ..independent(Mark::Incomplete, returns(None))
        },
    ]
    .into()
}
impl Grid {
    fn coverage(&self) -> Coverage {
        let saves: BTreeSet<Save> = self.save.iter().copied().collect();
        assert_eq!(saves, [Save::Arrival, Save::Escape].into());
        assert_eq!(self.save.len(), saves.len());
        let group = Coverage {
            slots: self.slot.iter().copied().collect(),
            copies: self.copy.iter().copied().collect(),
            mark: self.mark,
            inputs: self.trial.iter().map(|t| t.input()).collect(),
        };
        assert_eq!(group.slots.len(), self.slot.len());
        assert_eq!(group.copies.len(), self.copy.len());
        assert_eq!(group.inputs.len(), self.trial.len());
        group
    }
}
fn storage_group(v: &Vector) -> Option<&Group> {
    match &v.action {
        Action::Storage(g) => Some(g),
        Action::Boundary(_) | Action::Work(_) | Action::Single(..) | Action::Observed { .. } => {
            None
        }
    }
}
pub(crate) fn validate(vectors: &NonEmpty<Vector>) {
    let ids: BTreeSet<&String> = vectors.iter().map(|v| &v.id).collect();
    assert_eq!(ids.len(), vectors.len());
    let groups: Vec<&Group> = vectors.iter().filter_map(storage_group).collect();
    assert_eq!(groups.len(), 8);
    let actual: BTreeSet<Coverage> = groups.iter().map(|g| g.storage.coverage()).collect();
    assert_eq!(actual, required());
    assert_eq!(groups.iter().flat_map(|g| g.cases()).count(), 314);
}
fn blank_profile() -> PlayerProfile {
    use save_files::NO_PLAY_TIME;
    let gear = Gear {
        items: Set::default(),
        beams: Set::default(),
        unnamed: UnnamedParts::NONE,
    };
    PlayerProfile {
        owned: gear,
        in_use: gear,
        controls: types::save_files::default_controls(),
        directions: EnumMap::from_fn(|direction| {
            Binding::Button(match direction {
                MoveDirection::Up => ControllerButton::Up,
                MoveDirection::Down => ControllerButton::Down,
                MoveDirection::Left => ControllerButton::Left,
                MoveDirection::Right => ControllerButton::Right,
            })
        }),
        settings: Settings::default(),
        energy: Stock::EMPTY,
        reserves: Stock::EMPTY,
        reserve_mode: Stored::Known(ReserveMode::NoTank),
        spare_supply_word: 0,
        ammunition: EnumMap::default(),
        weapon: None,
        play_time: NO_PLAY_TIME,
        placement_disabled: 0,
        startup_word: 0,
        retained: RetainedWords(Vec::new()),
    }
}
fn blank() -> RunSnapshot {
    use save_files::{ContentFlags, Progress};
    let profile = blank_profile();
    let progress = Progress {
        events: Set::default(),
        bosses: EnumMap::default(),
        item_count: 0,
        items: ContentFlags::default(),
        changed_locations: ContentFlags::default(),
        doors: ContentFlags::default(),
        stations: ContentFlags::default(),
        elevators: ContentFlags::default(),
        maps_collected: Set::default(),
        pass_through: RetainedWords(Vec::new()),
    };
    RunSnapshot {
        profile,
        progress,
        maps: save_files::blank_maps(),
        restart: RestartPoint {
            destination: Destination::Intro,
            area: StoredArea::Known(Area::Crateria),
            station: StationId(0),
        },
        tail: RetainedWords(Vec::new()),
        history: Vec::new(),
    }
}
fn cleared() -> StoredRun {
    StoredRun {
        run: blank(),
        check: CheckValue(0),
    }
}
fn history(first: u8, last: u8) -> Vec<MapContribution> {
    [first, last]
        .map(|value| MapContribution {
            area: Area::Crateria,
            position: 0,
            value,
        })
        .to_vec()
}
fn cells(visible: u8, omitted: u8) -> ExploredCells {
    let mut map = ExploredCells::zeroed();
    let a = map.as_mut_slice().first_mut().unwrap();
    *a = visible;
    let second = map.as_mut_slice().get_mut(1).unwrap();
    *second = omitted;
    map
}
fn visible(run: &RunSnapshot) -> u8 {
    *run.maps[Area::Crateria].as_slice().first().unwrap()
}
#[derive(Debug, PartialEq, Eq)]
enum Rules {
    Capture,
    ReadOnly,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Timing {
    Before,
    After,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scan {
    Direct,
    Boot,
}
impl StorageRules for Rules {
    fn cleared(&self) -> StoredRun {
        cleared()
    }
    fn project(&self, run: &RunSnapshot) -> Result<StoredRun, ControllerButton> {
        assert_eq!(*self, Self::Capture);
        project(run)
    }
}
fn project(run: &RunSnapshot) -> Result<StoredRun, ControllerButton> {
    if run.profile.controls[Control::Shoot] == Binding::Button(ControllerButton::Start) {
        return Err(ControllerButton::Start);
    }
    let cell = visible(run);
    let stored = RunSnapshot {
        maps: maps(cell, 0),
        history: if run.history.last().map(|h| h.value) == Some(cell) {
            run.history.clone()
        } else {
            history(cell, cell)
        },
        ..run.clone()
    };
    let sum = stored
        .history
        .iter()
        .map(|part| u16::from(part.value))
        .chain([run.profile.energy.count, run.progress.item_count])
        .chain(run.tail.words().iter().copied())
        .fold(0, u16::wrapping_add);
    Ok(StoredRun {
        run: stored,
        check: CheckValue(sum),
    })
}
type Owner = SaveFiles<Rules>;
fn working(run: &RunSnapshot) -> WorkingRun {
    WorkingRun {
        profile: run.profile.clone(),
        maps: run.maps.clone(),
    }
}
fn mount(records: Cartridge) -> Owner {
    SaveFiles::new(
        Rules::ReadOnly,
        SaveFilesState::power_on(records, working(&blank())),
    )
}
fn transfer(owner: Owner) -> Owner {
    let saved = toml::to_string(&owner.state).unwrap();
    drop(owner);
    SaveFiles::new(Rules::ReadOnly, toml::from_str(&saved).unwrap())
}
fn reopen(owner: Owner) -> Owner {
    let saved = toml::to_string(&owner.state.cartridge).unwrap();
    drop(owner);
    mount(toml::from_str(&saved).unwrap())
}
fn valid(payload: StoredRun) -> SlotRecord {
    let copy = RetainedCheck::Complete(payload.check);
    SlotRecord {
        primary: copy,
        mirror: copy,
        payload,
    }
}
fn ordinary() -> SlotRecord {
    let base = blank();
    let run = RunSnapshot {
        profile: PlayerProfile {
            energy: Stock {
                count: 41,
                capacity: 99,
            },
            ..base.profile
        },
        restart: RestartPoint {
            destination: Destination::Unrecognized(OpaqueValue::Word(401)),
            ..base.restart
        },
        ..base
    };
    valid(StoredRun {
        run,
        check: CheckValue(401),
    })
}
struct Milestone {
    end: SaveFrameEnd,
    work: SaveWork,
}
const fn milestone(stage: WriteStage) -> Milestone {
    match stage {
        WriteStage::PayloadWritten => Milestone {
            end: SaveFrameEnd::FirstMilestone,
            work: SaveWork::PayloadWritten,
        },
        WriteStage::ChecksWritten => Milestone {
            end: SaveFrameEnd::Finished,
            work: SaveWork::Saved,
        },
    }
}
impl Save {
    const fn restart(self) -> RestartPoint {
        match self {
            Self::Arrival => RestartPoint {
                destination: Destination::CeresArrival,
                area: StoredArea::Known(Area::Ceres),
                station: StationId(0),
            },
            Self::Escape => RestartPoint {
                destination: Destination::ZebesFlight,
                area: StoredArea::Known(Area::Crateria),
                station: StationId(3),
            },
        }
    }
    fn write(self, o: &mut Owner, stage: WriteStage) {
        match self {
            Self::Arrival => {
                let Milestone { end, work } = milestone(stage);
                assert_eq!(o.end_frame(HAND, end), Ok(work));
            }
            Self::Escape => {
                let run = o.state.run.clone().unwrap();
                let live = LiveRun {
                    snapshot: &run,
                    explored: &run.maps[Area::Crateria],
                };
                o.write_file(
                    SaveCut::CeresEscape {
                        area: Area::Crateria,
                        station: StationId(3),
                    },
                    live,
                    stage,
                )
                .unwrap();
            }
        }
    }
}
const HAND: FrameOfWork = FrameOfWork::Flight(FlightFrame::HandsOn);
fn choose(o: &mut Owner, slot: Slot) -> RunSnapshot {
    let report = o.menu_files().unwrap();
    let valid: Set<Slot> = report.valid_files();
    assert_eq!(
        o.state.menu,
        save_files::MenuInspection::Inspected {
            valid,
            cursor: report.cursor
        }
    );
    loaded(o.choose_file(slot, ChoiceStage::ChoiceLoaded).unwrap()).run
}

fn maps(value: u8, omitted: u8) -> EnumMap<Area, ExploredCells> {
    save_files::blank_maps().map(|area, empty| {
        if area == Area::Crateria {
            cells(value, omitted)
        } else {
            empty
        }
    })
}
fn replace_record(records: Cartridge, slot: Slot, record: SlotRecord) -> Cartridge {
    let mut replacement = Some(record);
    Cartridge {
        slots: records.slots.map(|key, current| {
            if key == slot {
                replacement.take().unwrap_or(current)
            } else {
                current
            }
        }),
        ..records
    }
}
fn edit_visible(o: &mut Owner, value: u8) {
    let run = o.state.run.as_mut().unwrap();
    let first = run.maps[Area::Crateria].as_mut_slice().first_mut().unwrap();
    *first = value;
}
fn assert_omitted(o: &Owner, t: Trial) {
    let run = o.state.run.as_ref().unwrap();
    let expected = match t.start {
        Start::Supply => t.omitted.unwrap_or(7),
        Start::Reload | Start::Keep | Start::Reread => 0,
    };
    assert_eq!(run.maps[Area::Crateria].as_slice().get(1), Some(&expected));
}
impl Case {
    fn snapshot(self) -> RunSnapshot {
        let t = self.t;
        let base = blank();
        let supplied = t.start == Start::Supply;
        RunSnapshot {
            profile: PlayerProfile {
                energy: Stock {
                    count: t.energy.unwrap_or(57),
                    capacity: 100,
                },
                ..base.profile
            },
            progress: save_files::Progress {
                item_count: t.items.unwrap_or(19),
                ..base.progress
            },
            tail: RetainedWords(Vec::from([t.retained.unwrap_or(0)])),
            history: history(t.earlier.unwrap_or(5), 5),
            maps: maps(5, if supplied { t.omitted.unwrap_or(7) } else { 0 }),
            restart: if supplied {
                base.restart
            } else {
                self.save.restart()
            },
        }
    }
    fn records(self, run: &RunSnapshot) -> Cartridge {
        let slot = self.slot.slot();
        let t = self.t;
        let records = Cartridge {
            slots: EnumMap::from_fn(|_| ordinary()),
            selection: Some(slot),
            mark: match self.mark {
                Mark::Completed => Completion::Completed,
                Mark::Incomplete => Completion::Incomplete,
                Mark::Other => Completion::Other,
            },
        };
        if t.start == Start::Supply {
            return records;
        }
        let check = CheckValue(
            [
                57,
                19,
                u16::from(t.earlier.unwrap()),
                5,
                t.retained.unwrap_or(0),
            ]
            .into_iter()
            .sum(),
        );
        replace_record(
            records,
            slot,
            valid(StoredRun {
                run: run.clone(),
                check,
            }),
        )
    }
    fn returned(self, mut o: Owner) -> Owner {
        let slot = self.slot.slot();
        edit_visible(&mut o, 9);
        assert_omitted(&o, self.t);
        let mut writer = SaveFiles::new(Rules::Capture, o.state);
        self.save.write(&mut writer, WriteStage::ChecksWritten);
        let middle = &writer.state.cartridge.slots[slot];
        assert_eq!(middle.payload.run.history, history(9, 9));
        assert_eq!(middle.payload.check, CheckValue(94));
        assert_eq!(*middle, valid(middle.payload.clone()));
        let mut next = intermediate(writer, slot, self.t);
        edit_visible(&mut next, 5);
        next
    }
    fn checks(self, old: SlotRecord) -> SlotRecord {
        let spare = || RetainedCheck::Complete(CheckValue(self.t.spare.unwrap()));
        match self.copy {
            Copies::Primary => SlotRecord {
                primary: spare(),
                ..old
            },
            Copies::Mirror => SlotRecord {
                mirror: spare(),
                ..old
            },
            Copies::Both => old,
            Copies::Broken => SlotRecord {
                primary: RetainedCheck::Malformed,
                mirror: RetainedCheck::Malformed,
                ..old
            },
        }
    }
    fn initial(self) -> Owner {
        let slot = self.slot.slot();
        let run = self.snapshot();
        let mut o = mount(self.records(&run));
        let started = choose(&mut o, slot);
        if self.t.start == Start::Supply {
            o.state.hold_run(run);
        } else {
            assert_eq!(started, run);
        }
        if matches!(self.t.start, Start::Keep | Start::Reread) {
            o = self.returned(o);
        }
        if let Some(edit) = self.t.edit {
            edit_visible(&mut o, edit);
        }
        let record = self.checks(o.state.cartridge.slots[slot].clone());
        SaveFiles::new(
            Rules::Capture,
            SaveFilesState {
                cartridge: replace_record(o.state.cartridge, slot, record),
                ..o.state
            },
        )
    }
    fn expected(self, live: &RunSnapshot) -> StoredRun {
        let value = self.t.edit.unwrap_or(5);
        let first = if self.t.start == Start::Reread || value != 5 {
            value
        } else {
            self.t.earlier.unwrap_or(5)
        };
        let run = RunSnapshot {
            restart: self.save.restart(),
            maps: maps(value, 0),
            history: history(first, value),
            ..live.clone()
        };
        StoredRun {
            run,
            check: CheckValue(self.t.class),
        }
    }
    fn exercise(self) {
        let mut o = self.initial();
        let slot = self.slot.slot();
        let captured = self.expected(o.state.run.as_ref().unwrap());
        let record = SlotRecord {
            payload: captured.clone(),
            ..o.state.cartridge.slots[slot].clone()
        };
        let partial = SaveFilesState {
            cartridge: replace_record(o.state.cartridge.clone(), slot, record),
            pending: PendingAction::Write {
                slot,
                check: captured.check,
            },
            ..o.state.clone()
        };
        assert_omitted(&o, self.t);
        self.save.write(&mut o, WriteStage::PayloadWritten);

        assert_eq!(o.state, partial, "{self:?}");
        let records = toml::to_string(&o.state.cartridge).unwrap();
        let checkpoint = toml::to_string(&o.state).unwrap();
        drop(o);
        for boot in [Scan::Direct, Scan::Boot] {
            let fresh = mount(toml::from_str(&records).unwrap());
            assert_eq!(fresh.state.cartridge, partial.cartridge);
            inspect(fresh, self, boot, &captured);
        }
        for before in [Timing::Before, Timing::After] {
            let source = SaveFiles::new(Rules::ReadOnly, toml::from_str(&checkpoint).unwrap());
            assert_eq!(source.state, partial);
            finish(source, slot, &captured, before);
        }
    }
}
fn intermediate(o: Owner, slot: Slot, t: Trial) -> Owner {
    if t.start == Start::Reread {
        let mut next = reopen(o);
        let loaded_run = choose(&mut next, slot);
        assert_eq!(loaded_run.history, history(9, 9));
        next
    } else {
        let next = transfer(o);
        assert_eq!(
            next.state.run.as_ref().unwrap().history,
            history(t.earlier.unwrap(), 5)
        );
        next
    }
}
fn change(o: &mut Owner) {
    let run = o.state.run.as_mut().unwrap();

    let controls = run.profile.controls.map(|key, old| {
        if key == Control::Shoot {
            Binding::Button(ControllerButton::Start)
        } else {
            old
        }
    });
    let profile = PlayerProfile {
        energy: Stock {
            count: 2,
            ..run.profile.energy
        },
        controls,
        ..run.profile.clone()
    };
    let progress = save_files::Progress {
        item_count: 28,
        ..run.progress.clone()
    };
    *run = RunSnapshot {
        profile,
        progress,
        maps: maps(3, 0),
        ..run.clone()
    };
}
fn finish(mut source: Owner, slot: Slot, captured: &StoredRun, timing: Timing) {
    let before = timing == Timing::Before;
    if before {
        change(&mut source);
    }
    let mut expected = source.state.clone();
    let mut o = transfer(source);
    assert_eq!(o.state, expected);
    if !before {
        change(&mut o);
        expected.run.clone_from(&o.state.run);
    }
    refusals(&mut o, slot, &expected);
    if before {
        o.continue_write().unwrap();
    } else {
        assert_eq!(
            o.end_frame(HAND, SaveFrameEnd::Finished),
            Ok(SaveWork::Nothing)
        );
    }
    let completed = SaveFilesState {
        cartridge: replace_record(expected.cartridge, slot, valid(captured.clone())),
        pending: PendingAction::Idle,
        ..expected
    };
    assert_eq!(o.state, completed);
    assert_eq!(o.continue_write(), Err(Refusal::NothingToComplete));
    assert_eq!(o.state, completed);

    let mut fresh = reopen(o);
    assert_eq!(choose(&mut fresh, slot), captured.run);
    assert_eq!(fresh.state.working, working(&captured.run));
    assert_eq!(fresh.read_slot(slot).unwrap().copied, *captured);
}
fn uninspected(o: &mut Owner, slot: Slot) {
    let before = o.state.clone();
    assert_eq!(before.menu, save_files::MenuInspection::Uninspected);
    assert_eq!(
        o.choose_file(slot, ChoiceStage::ChoiceLoaded),
        Err(Refusal::MenuUninspected)
    );
    assert_eq!(o.state, before);
}
fn startup(o: &mut Owner, slot: Slot, result: ResultKind) {
    let saved = result == ResultKind::Saved;
    let old = o.state.cartridge.clone();
    let report = o.boot_files().unwrap();
    let first_failed = slot == Slot::First && !saved;
    assert_eq!(report.inspected.len(), if first_failed { 2 } else { 1 });
    assert_eq!(
        report.demos.sets(),
        if old.mark == Completion::Completed {
            4
        } else {
            3
        }
    );
    assert_eq!(o.state.cartridge.mark, old.mark);
    assert_eq!(
        report.inspected.first().unwrap().copied,
        old.slots[Slot::First].payload
    );
    assert_eq!(report.inspected.first().unwrap().is_valid(), !first_failed);
    assert_eq!(
        o.state.working,
        working(&report.inspected.last().unwrap().copied.run)
    );
    uninspected(o, slot);
}
fn inspect(mut o: Owner, case: Case, scan: Scan, captured: &StoredRun) {
    let slot = case.slot.slot();
    let boot = scan == Scan::Boot;
    let result = case.t.result;
    assert_eq!(o.state.active, None);
    assert_eq!(o.state.pending, PendingAction::Idle);
    assert_eq!(o.state.run, None);
    assert_eq!(o.state.cartridge.selection, Some(slot));
    uninspected(&mut o, slot);
    let saved = result == ResultKind::Saved;
    let records = o.state.cartridge.clone();
    if boot {
        startup(&mut o, slot, result);
    }
    let cleared_first = boot && slot == Slot::First && !saved;
    let present = saved || (cleared_first && result == ResultKind::Cleared);
    let copied = if cleared_first {
        cleared()
    } else {
        captured.clone()
    };
    let valid = if present {
        Set::from_fn(|_| true)
    } else {
        Set::from_fn(|key| key != slot)
    };
    let menu = verify_menu(&mut o, slot, valid, &copied);
    let after = after_scan(records, slot, result);
    assert_eq!(o.state.cartridge, after);
    let last = if slot == Slot::Third && !present {
        Slot::Second
    } else {
        Slot::Third
    };
    assert_eq!(o.state.working, working(&after.slots[last].payload.run));
    verify_choice(o, case, &after, menu);
}
fn after_scan(records: Cartridge, slot: Slot, result: ResultKind) -> Cartridge {
    if result == ResultKind::Saved {
        return records;
    }
    let record = SlotRecord {
        payload: cleared(),
        ..records.slots[slot].clone()
    };
    replace_record(records, slot, record)
}
fn verify_choice(mut o: Owner, case: Case, records: &Cartridge, menu: save_files::MenuInspection) {
    let slot = case.slot.slot();
    let result = case.t.result;
    let pending = SaveFilesState {
        active: Some(slot),
        pending: PendingAction::Choice(slot),
        ..o.state.clone()
    };
    assert_eq!(
        o.choose_file(slot, ChoiceStage::SelectionWritten),
        Ok(ChoiceProgress::SelectionWritten)
    );
    assert_eq!(o.state, pending);
    let mut restored = transfer(o);
    assert_eq!(restored.state, pending);
    let start = restored.continue_choice().unwrap();
    assert_eq!(start.receipt.copied, records.slots[slot].payload);
    assert_eq!(start.receipt.is_valid(), result != ResultKind::Fresh);
    if result == ResultKind::Fresh {
        let fresh = fresh_run(&pending.working);
        assert_eq!(start.run, fresh);
    } else {
        assert_eq!(start.run, records.slots[slot].payload.run);
    }
    assert_eq!(restored.state.run.as_ref(), Some(&start.run));
    assert_eq!(restored.state.pending, PendingAction::Idle);
    assert_eq!(restored.state.working, working(&start.run));
    let later = restored.read_slot(slot).unwrap();
    assert_eq!(later, start.receipt);
    assert_eq!(restored.state.menu, menu);
    assert_eq!(&restored.state.cartridge, records);
    assert_eq!(restored.state.working, working(&start.run));

    let _ = restored.boot_files().unwrap();
    uninspected(&mut restored, slot);
}

#[test]
fn checkpoint_keeps_the_pending_value_separate_from_the_record() {
    let slot = Slot::Second;
    let mut o = mount(Cartridge {
        selection: Some(Slot::Third),
        mark: Completion::Other,
        slots: EnumMap::from_fn(|_| ordinary()),
    });
    let _ = choose(&mut o, slot);
    let check = CheckValue(1234);
    let mut state = checkpoint(
        o.state,
        slot,
        [CheckValue(16), CheckValue(17)],
        PendingAction::Write { slot, check },
    );
    state.activate(Slot::First);
    let expected = state.clone();
    let mut restored = transfer(SaveFiles::new(o.rules, state));
    assert_eq!(restored.state, expected);
    assert_eq!(
        restored.state.menu,
        save_files::MenuInspection::Inspected {
            valid: Set::from_fn(|_| true),
            cursor: Slot::Third
        }
    );
    assert_eq!(restored.state.cartridge.selection, Some(slot));
    let completed = checkpoint(expected, slot, [check, check], PendingAction::Idle);
    restored.complete_pending().unwrap();
    assert_eq!(restored.state, completed);
    let receipt = restored.read_slot(slot).unwrap();
    assert_eq!(receipt.copied.check, CheckValue(401));
    assert_eq!(receipt.is_valid(), receipt.copied.check == check);
}
fn refusals(o: &mut Owner, slot: Slot, expected: &SaveFilesState) {
    assert_eq!(
        o.end_frame(HAND, SaveFrameEnd::FirstMilestone),
        Ok(SaveWork::Nothing)
    );
    assert_eq!(&o.state, expected);
    assert_eq!(o.frame_of_work(HAND), Err(Refusal::ActionPending));
    let run = o.state.run.clone().unwrap();
    let direct = LiveRun {
        snapshot: &run,
        explored: &run.maps[Area::Ceres],
    };
    assert_eq!(
        o.write_file(SaveCut::CeresArrival, direct, WriteStage::ChecksWritten),
        Err(Refusal::ActionPending)
    );
    assert_eq!(o.menu_files(), Err(Refusal::ActionPending));
    assert_eq!(o.read_slot(slot), Err(Refusal::ActionPending));
    assert_eq!(
        o.choose_file(slot, ChoiceStage::ChoiceLoaded),
        Err(Refusal::ActionPending)
    );
    assert_eq!(&o.state, expected);
}

fn fresh_run(working: &WorkingRun) -> RunSnapshot {
    let base = blank();
    RunSnapshot {
        profile: PlayerProfile {
            energy: Stock {
                count: 99,
                capacity: 99,
            },
            startup_word: 1,
            placement_disabled: 1,
            retained: working.profile.retained.clone(),
            ..base.profile
        },
        ..base
    }
}
fn checkpoint(
    state: SaveFilesState,
    slot: Slot,
    [primary, mirror]: [CheckValue; 2],
    pending: PendingAction,
) -> SaveFilesState {
    let record = SlotRecord {
        primary: RetainedCheck::Complete(primary),
        mirror: RetainedCheck::Complete(mirror),
        ..state.cartridge.slots[slot].clone()
    };
    SaveFilesState {
        cartridge: replace_record(state.cartridge, slot, record),
        pending,
        ..state
    }
}
fn verify_menu(
    o: &mut Owner,
    slot: Slot,
    valid: Set<Slot>,
    copied: &StoredRun,
) -> save_files::MenuInspection {
    let report = o.menu_files().unwrap();
    assert_eq!(report.valid_files(), valid);
    assert_eq!(report.cursor, slot);
    let menu = save_files::MenuInspection::Inspected {
        valid,
        cursor: slot,
    };
    assert_eq!(o.state.menu, menu);
    let receipt = report.receipts.iter().find(|r| r.slot == slot).unwrap();
    assert_eq!(&receipt.copied, copied);
    menu
}
