use super::*;
use save_files::{MapContribution, MenuInspection as Inspection, RestartPoint, SaveFrameEnd};
use std::collections::BTreeSet;
use types::Set;
use types::save_files::Control;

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
pub(crate) fn validate(vectors: &NonEmpty<Vector>) {
    let groups: Vec<_> = vectors
        .iter()
        .filter_map(|v| {
            if let Action::Storage(g) = &v.action {
                Some(g)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(groups.len(), 8);
    let ids: BTreeSet<_> = vectors.iter().map(|v| &v.id).collect();
    assert_eq!(ids.len(), vectors.len());
    let mut inputs = BTreeSet::new();
    let mut families = BTreeSet::new();
    for group in groups {
        assert!(
            families.insert(
                group
                    .storage
                    .family()
                    .expect("compatible storage dimensions")
            )
        );
        for c in group.cases() {
            let t = c.t;
            check_trial(c);
            let key = (
                c.slot,
                c.save,
                c.copy,
                c.mark,
                t.start,
                t.spare,
                t.energy.unwrap_or(57),
                t.items.unwrap_or(19),
                t.earlier.unwrap_or(5),
                t.retained.unwrap_or(0),
                t.edit.unwrap_or(5),
                t.omitted.unwrap_or(7),
            );
            assert!(inputs.insert(key), "{key:?}");
        }
    }
    assert_eq!(inputs.len(), 314);
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    Retained,
    Collision,
    Cleared,
    Whole,
    History,
    Reload,
    ReturnWithSpare,
    ReturnBoth,
}

impl Grid {
    fn family(&self) -> Option<Family> {
        let slots: BTreeSet<_> = self.slot.iter().copied().collect();
        let copies: BTreeSet<_> = self.copy.iter().copied().collect();
        let starts: BTreeSet<_> = self.trial.iter().map(|t| t.start).collect();
        assert_eq!(self.save.len(), 2);
        let all: BTreeSet<_> = [SlotLabel::A, SlotLabel::B, SlotLabel::C].into();
        let independent: BTreeSet<_> = [Copies::Primary, Copies::Mirror].into();
        let supply: BTreeSet<_> = [Start::Supply].into();
        let returns: BTreeSet<_> = [Start::Keep, Start::Reread].into();
        Some(match (self.mark, self.trial.len()) {
            (Mark::Incomplete, 9) if slots == all && copies == independent && starts == supply => {
                Family::Retained
            }
            (Mark::Incomplete, 1)
                if slots == [SlotLabel::B].into()
                    && copies == [Copies::Mirror].into()
                    && starts == supply =>
            {
                Family::Collision
            }
            (Mark::Completed, 3) if slots == all && copies == independent && starts == supply => {
                Family::Cleared
            }
            (Mark::Completed, 1)
                if slots == all
                    && copies == [Copies::Both, Copies::Broken].into()
                    && starts == supply =>
            {
                Family::Whole
            }
            (Mark::Other, 8) if slots == all && copies == independent && starts == supply => {
                Family::History
            }
            (Mark::Incomplete, 2)
                if slots == all && copies == independent && starts == [Start::Reload].into() =>
            {
                Family::Reload
            }
            (Mark::Incomplete, 2) if slots == all && copies == independent && starts == returns => {
                Family::ReturnWithSpare
            }
            (Mark::Incomplete, 2)
                if slots == all && copies == [Copies::Both].into() && starts == returns =>
            {
                Family::ReturnBoth
            }
            _ => return None,
        })
    }
}
fn check_trial(c: Case) {
    let t = c.t;
    assert_eq!(
        t.spare.is_some(),
        matches!(c.copy, Copies::Primary | Copies::Mirror)
    );
    if t.start == Start::Supply {
        assert!(t.edit.is_none() || t.earlier.is_some());
        assert!(t.items.is_none() || t.energy.is_some());
    } else {
        assert!(
            t.earlier.is_some() && t.energy.is_none() && t.items.is_none() && t.omitted.is_none()
        );
        assert_eq!(t.start == Start::Reload, t.edit.is_some());
        assert_eq!(t.start == Start::Reload, t.retained.is_some());
    }
}
fn blank() -> RunSnapshot {
    use save_files::{ContentFlags, NO_PLAY_TIME, Progress, RetainedWords};
    use types::supplies::Stock;
    let gear = Gear {
        items: Set::default(),
        beams: Set::default(),
        unnamed: UnnamedParts::NONE,
    };
    let profile = PlayerProfile {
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
        retained: RetainedWords(vec![]),
    };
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
        pass_through: RetainedWords(vec![]),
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
        tail: RetainedWords(vec![]),
        history: vec![],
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
    *map.as_mut_slice().get_mut(1).unwrap() = omitted;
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
    let mut stored = run.clone();
    stored.maps = save_files::blank_maps();
    stored.maps[Area::Crateria] = cells(cell, 0);
    if run.history.last().map(|h| h.value) != Some(cell) {
        stored.history = history(cell, cell);
    }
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
    let mut run = blank();
    run.profile.energy.count = 41;
    run.profile.energy.capacity = 99;
    run.restart.destination = Destination::Unrecognized(OpaqueValue::Word(401));
    valid(StoredRun {
        run,
        check: CheckValue(401),
    })
}
const fn milestone(stage: WriteStage) -> (SaveFrameEnd, SaveWork) {
    match stage {
        WriteStage::PayloadWritten => (SaveFrameEnd::FirstMilestone, SaveWork::PayloadWritten),
        WriteStage::ChecksWritten => (SaveFrameEnd::Finished, SaveWork::Saved),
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
                let (end, work) = milestone(stage);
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
        Inspection::Inspected {
            valid,
            cursor: report.cursor
        }
    );
    loaded(o.choose_file(slot, ChoiceStage::ChoiceLoaded).unwrap()).run
}
impl Case {
    fn initial(self) -> Owner {
        let slot = self.slot.slot();
        let t = self.t;
        let mut run = blank();
        run.profile.energy.count = t.energy.unwrap_or(57);
        run.profile.energy.capacity = 100;
        run.progress.item_count = t.items.unwrap_or(19);
        run.tail = save_files::RetainedWords(vec![t.retained.unwrap_or(0)]);
        run.history = history(t.earlier.unwrap_or(5), 5);
        run.maps[Area::Crateria] = cells(5, t.omitted.unwrap_or(7));
        let mark = match self.mark {
            Mark::Completed => Completion::Completed,
            Mark::Incomplete => Completion::Incomplete,
            Mark::Other => Completion::Other,
        };
        let mut records = Cartridge {
            slots: EnumMap::from_fn(|_| ordinary()),
            selection: Some(slot),
            mark,
        };
        if t.start == Start::Supply {
            assert!(t.edit.is_none() || t.earlier.is_some());
            assert!(t.items.is_none() || t.energy.is_some());
        } else {
            run.restart = self.save.restart();
            run.maps[Area::Crateria] = cells(5, 0);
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
            records.slots[slot] = valid(StoredRun {
                run: run.clone(),
                check,
            });
        }
        let mut o = mount(records);
        let started = choose(&mut o, slot);
        if t.start == Start::Supply {
            o.state.hold_run(run);
        } else {
            assert_eq!(started, run);
        }
        if matches!(t.start, Start::Keep | Start::Reread) {
            o.state.run.as_mut().unwrap().maps[Area::Crateria] = cells(9, 0);
            o.rules = Rules::Capture;
            self.save.write(&mut o, WriteStage::ChecksWritten);
            let middle = &o.state.cartridge.slots[slot];
            assert_eq!(middle.payload.run.history, history(9, 9));
            assert_eq!(middle.payload.check, CheckValue(94));
            assert_eq!(*middle, valid(middle.payload.clone()));
            o = intermediate(o, slot, t);
            o.state.run.as_mut().unwrap().maps[Area::Crateria] = cells(5, 0);
        } else if let Some(edit) = t.edit {
            o.state.run.as_mut().unwrap().maps[Area::Crateria] =
                cells(edit, t.omitted.unwrap_or(0));
        }
        let r = &mut o.state.cartridge.slots[slot];
        match self.copy {
            Copies::Primary => r.primary = RetainedCheck::Complete(CheckValue(t.spare.unwrap())),
            Copies::Mirror => r.mirror = RetainedCheck::Complete(CheckValue(t.spare.unwrap())),
            Copies::Both => {}
            Copies::Broken => {
                r.primary = RetainedCheck::Malformed;
                r.mirror = RetainedCheck::Malformed;
            }
        }
        o
    }
    fn expected(self, live: &RunSnapshot) -> StoredRun {
        let mut run = live.clone();
        run.restart = self.save.restart();
        let value = self.t.edit.unwrap_or(5);
        run.maps = save_files::blank_maps();
        run.maps[Area::Crateria] = cells(value, 0);
        let first = if self.t.start == Start::Reread || value != 5 {
            value
        } else {
            self.t.earlier.unwrap_or(5)
        };
        run.history = history(first, value);
        StoredRun {
            run,
            check: CheckValue(self.t.class),
        }
    }
    fn exercise(self) {
        let mut o = self.initial();
        let slot = self.slot.slot();
        let mut partial = o.state.clone();
        let captured = self.expected(partial.run.as_ref().unwrap());
        partial.cartridge.slots[slot].payload = captured.clone();
        partial.pending = PendingAction::Write {
            slot,
            check: captured.check,
        };
        o.rules = Rules::Capture;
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
    run.profile.energy.count = 2;
    run.progress.item_count = 28;
    run.maps[Area::Crateria] = cells(3, 0);
    run.profile.controls[Control::Shoot] = Binding::Button(ControllerButton::Start);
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
    assert_eq!(
        o.end_frame(HAND, SaveFrameEnd::FirstMilestone),
        Ok(SaveWork::Nothing)
    );
    assert_eq!(o.state, expected);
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
    assert_eq!(o.state, expected);
    if before {
        o.continue_write().unwrap();
    } else {
        assert_eq!(
            o.end_frame(HAND, SaveFrameEnd::Finished),
            Ok(SaveWork::Nothing)
        );
    }
    expected.cartridge.slots[slot] = valid(captured.clone());
    expected.pending = PendingAction::Idle;
    assert_eq!(o.state, expected);
    assert_eq!(o.continue_write(), Err(Refusal::NothingToComplete));
    assert_eq!(o.state, expected);

    let mut fresh = reopen(o);
    assert_eq!(choose(&mut fresh, slot), captured.run);
    assert_eq!(fresh.state.working, working(&captured.run));
    assert_eq!(fresh.read_slot(slot).unwrap().copied, *captured);
}
fn uninspected(o: &mut Owner, slot: Slot) {
    let before = o.state.clone();
    assert_eq!(before.menu, Inspection::Uninspected);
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
    let mut records = o.state.cartridge.clone();
    if boot {
        startup(&mut o, slot, result);
    }
    let cleared_first = boot && slot == Slot::First && !saved;
    let present = saved || (cleared_first && result == ResultKind::Cleared);
    let report = o.menu_files().unwrap();
    let valid = Set::from_fn(|key| key != slot || present);
    assert_eq!(report.valid_files(), valid);
    assert_eq!(report.cursor, slot);
    let menu = Inspection::Inspected {
        valid,
        cursor: slot,
    };
    assert_eq!(o.state.menu, menu);
    let receipt = report.receipts.iter().find(|r| r.slot == slot).unwrap();
    assert_eq!(
        receipt.copied,
        if cleared_first {
            cleared()
        } else {
            captured.clone()
        }
    );
    if !saved {
        records.slots[slot].payload = cleared();
    }
    assert_eq!(o.state.cartridge, records);
    let last = if slot == Slot::Third && !present {
        Slot::Second
    } else {
        Slot::Third
    };
    assert_eq!(o.state.working, working(&records.slots[last].payload.run));
    let mut pending = o.state.clone();
    pending.active = Some(slot);
    pending.pending = PendingAction::Choice(slot);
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
        let mut fresh = blank();
        fresh.profile.energy.count = 99;
        fresh.profile.energy.capacity = 99;
        fresh.profile.startup_word = 1;
        fresh.profile.placement_disabled = 1;
        fresh
            .profile
            .retained
            .clone_from(&pending.working.profile.retained);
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
    assert_eq!(restored.state.cartridge, records);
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
    o.state.cartridge.slots[slot].primary = RetainedCheck::Complete(CheckValue(16));
    o.state.cartridge.slots[slot].mirror = RetainedCheck::Complete(CheckValue(17));
    o.state.pending = PendingAction::Write { slot, check };
    o.state.activate(Slot::First);
    let mut expected = o.state.clone();
    let mut restored = transfer(o);
    assert_eq!(restored.state, expected);
    assert_eq!(
        restored.state.menu,
        Inspection::Inspected {
            valid: Set::from_fn(|_| true),
            cursor: Slot::Third
        }
    );
    assert_eq!(restored.state.cartridge.selection, Some(slot));
    expected.cartridge.slots[slot].primary = RetainedCheck::Complete(check);
    expected.cartridge.slots[slot].mirror = RetainedCheck::Complete(check);
    expected.pending = PendingAction::Idle;
    restored.complete_pending().unwrap();
    assert_eq!(restored.state, expected);
    let receipt = restored.read_slot(slot).unwrap();
    assert_eq!(receipt.copied.check, CheckValue(401));
    assert!(!receipt.is_valid());
}
