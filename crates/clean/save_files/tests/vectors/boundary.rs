use super::*;
use save_files::SaveFrameEnd;
use std::collections::BTreeSet;
use types::save_files::Control;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    UnknownActiveSlot,
    IncompatibleBindingFields,
    UnexpectedBindingContext,
    IncompatibleBindingRoute,
    MissingRunContext,
    MissingRunRoute,
    IncompatibleStartRoute,
    IncompatiblePendingRoute,
    StartPayload,
    MenuRefused,
    ChoiceRefused,
    MissingBaseRun,
    InitialWriteRefused,
    MissingStage,
    MissingEnd,
    UnexpectedWriter,
    MissingPayload,
    MissingState,
    UnexpectedWriterResult,
    MissingSavedRun,
    MissingSetupRun,
    MissingPendingRun,
    ChoiceContinuationRefused,
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

macro_rules! choices {
    ($($name:ident { $($item:ident),+ })+) => {$(
        #[derive(Clone,Copy,Debug,Deserialize,PartialEq,Eq,PartialOrd,Ord)]
        enum $name { $($item),+ }
    )+};
}
choices! {
 Route { Encode, Direct, EndFrame, FrameOfWork, FinishWrite, GameDirect, GameFrame }
 Field { Shoot, Up }
 Kind { Valid, Raw }
 End { First, Finished }
 Pending { Idle, Choice, Write }
 Run { MissingRun }
 Scene { Arrival }
 Outcome { Encoded, Written, Completed, Nothing, NoRunStarted, NoActiveSlot, ActionPending, UnencodableStart }
 State { Preserved, ChoiceCompleted, StoredPairCommitted }
 Image { Preserved }
 Retry { FreshSuccess }
 Payload { Full, Absent }
}

#[derive(Deserialize, Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
#[serde(try_from = "String")]
enum Active {
    None,
}
impl TryFrom<String> for Active {
    type Error = Failure;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "none" => Ok(Self::None),
            _ => Err(Failure::UnknownActiveSlot),
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Group {
    encoding_boundary: NonEmpty<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    route: Route,
    start_at: Option<NonEmpty<Field>>,
    binding: Option<NonEmpty<Kind>>,
    binding_at: Option<NonEmpty<Field>>,
    end: Option<NonEmpty<End>>,
    pending: Option<NonEmpty<Pending>>,
    active: Option<Active>,
    run: Option<Run>,
    scene: Option<Scene>,
    result: Outcome,
    state: Option<State>,
    image: Option<Image>,
    retry: Option<Retry>,
    payload: Option<Payload>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Input {
    Start(Field),
    Assigned(Kind, Field),
    Valid,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Case {
    route: Route,
    input: Input,
    end: Option<End>,
    pending: Option<Pending>,
    active: Option<Active>,
    run: Option<Run>,
    scene: Option<Scene>,
}

fn axis<T: Copy>(values: Option<&NonEmpty<T>>) -> Vec<Option<T>> {
    match values {
        None => Vec::from([None]),
        Some(items) => items.iter().copied().map(Some).collect(),
    }
}

impl Row {
    fn row_cases(&self) -> Result<Vec<RowCase<'_>>, Failure> {
        Ok(self
            .cases()?
            .into_iter()
            .map(|case| RowCase { row: self, case })
            .collect())
    }
    fn cases(&self) -> Result<Vec<Case>, Failure> {
        let inputs: Vec<Input> = match (&self.start_at, &self.binding, &self.binding_at, self.run) {
            (Some(fields), None, None, None) => fields.iter().copied().map(Input::Start).collect(),
            (None, Some(kinds), Some(fields), None) => kinds
                .iter()
                .flat_map(|&kind| {
                    fields
                        .iter()
                        .map(move |&field| Input::Assigned(kind, field))
                })
                .collect(),
            (None, Some(kinds), None, Some(Run::MissingRun))
                if kinds.len() == 1 && *kinds.first() == Kind::Valid =>
            {
                Vec::from([Input::Valid])
            }
            (None, None, None, Some(Run::MissingRun)) => Vec::from([Input::Missing]),
            _ => Err(Failure::IncompatibleBindingFields)?,
        };
        Ok(inputs
            .into_iter()
            .flat_map(|input| self.expand(input))
            .collect())
    }
    fn expand(&self, input: Input) -> Vec<Case> {
        axis(self.end.as_ref())
            .into_iter()
            .flat_map(|end| {
                axis(self.pending.as_ref())
                    .into_iter()
                    .map(move |pending| Case {
                        route: self.route,
                        input,
                        end,
                        pending,
                        active: self.active,
                        run: self.run,
                        scene: self.scene,
                    })
            })
            .collect()
    }
}
struct Contract {
    family: Family,
    result: Outcome,
    state: Option<State>,
}
impl Contract {
    fn new(family: Family, result: Outcome, state: Option<State>) -> Self {
        Self {
            family,
            result,
            state,
        }
    }
    fn preserved(family: Family, result: Outcome) -> Self {
        Self::new(family, result, Some(State::Preserved))
    }
}
use End::{Finished, First};
use Input::{Assigned, Missing, Start, Valid};
use Outcome::{
    ActionPending, Completed, Encoded, NoActiveSlot, NoRunStarted, Nothing, UnencodableStart,
    Written,
};
use Pending::{Choice, Write};
use Route::{Direct, Encode, EndFrame, FinishWrite, GameDirect, GameFrame};
impl Case {
    fn contract(self) -> Result<Contract, Failure> {
        match self.input {
            Missing => self.missing_contract(),
            Start(_) if self.route != Encode => self.start_contract(),
            Start(_) | Assigned(..) | Valid => self.binding_contract(),
        }
    }
    fn binding_contract(self) -> Result<Contract, Failure> {
        use Family::{Bindings, Encoding, WriteOrder};
        if self.active.is_some() || self.scene.is_some() || self.pending.is_some() {
            return Err(Failure::UnexpectedBindingContext);
        }
        match (self.route, self.input, self.end) {
            (Encode, Start(_), None) => Ok(Contract::new(Encoding, UnencodableStart, None)),
            (Encode, Assigned(..), None) => Ok(Contract::new(Bindings, Encoded, None)),
            (Direct | GameDirect | EndFrame | GameFrame, Assigned(..), Some(_))
            | (Route::FrameOfWork, Assigned(..), Some(Finished)) => {
                Ok(Contract::new(Bindings, Written, None))
            }
            (Direct, Valid, Some(Finished)) => Ok(Contract::new(WriteOrder, Written, None)),
            _ => Err(Failure::IncompatibleBindingRoute),
        }
    }
    fn missing_contract(self) -> Result<Contract, Failure> {
        use Family::{FrameOrder, FramePending};
        let (Some(Active::None), None) = (self.active, self.scene) else {
            return Err(Failure::MissingRunContext);
        };
        match (self.route, self.pending, self.end) {
            (EndFrame | GameFrame, None, Some(_))
            | (Route::FrameOfWork, Some(_), Some(Finished)) => {
                Ok(Contract::preserved(FrameOrder, NoRunStarted))
            }
            (EndFrame | GameFrame, Some(Choice | Write), Some(First)) => {
                Ok(Contract::preserved(FramePending, Nothing))
            }
            (EndFrame | GameFrame, Some(Choice), Some(Finished)) => Ok(Contract::new(
                FramePending,
                Nothing,
                Some(State::ChoiceCompleted),
            )),
            _ => Err(Failure::MissingRunRoute),
        }
    }
    fn start_contract(self) -> Result<Contract, Failure> {
        use Family::{FrameOrder, FrameStart, GameOrder, WriteOrder, WriteStart};
        use Route::FrameOfWork;
        let hand_end =
            self.end == Some(Finished) || (self.route != FrameOfWork && self.end == Some(First));
        match (self.route, self.active, self.pending, self.scene) {
            (Direct, None, None, None) if hand_end => {
                Ok(Contract::preserved(WriteStart, UnencodableStart))
            }
            (Direct, Some(Active::None), None, None) if hand_end => {
                Ok(Contract::preserved(WriteOrder, NoActiveSlot))
            }
            (Direct, Some(Active::None), Some(Choice | Write), None) if hand_end => {
                Ok(Contract::preserved(WriteOrder, ActionPending))
            }
            (GameDirect, _, None, None)
            | (GameDirect, Some(Active::None), Some(Choice | Write), None)
                if hand_end =>
            {
                Ok(Contract::preserved(GameOrder, UnencodableStart))
            }
            (EndFrame | GameFrame | FrameOfWork, Some(Active::None), None, None) if hand_end => {
                Ok(Contract::preserved(FrameOrder, NoActiveSlot))
            }
            (EndFrame | GameFrame | FrameOfWork, None, None, None) if hand_end => {
                Ok(Contract::preserved(FrameStart, UnencodableStart))
            }
            (FrameOfWork, Some(Active::None), Some(Choice | Write), None) if hand_end => {
                Ok(Contract::preserved(FrameOrder, ActionPending))
            }
            (_, None, Some(pending), _) => self.pending_contract(pending),
            _ => Err(Failure::IncompatibleStartRoute),
        }
    }
    fn pending_contract(self, pending: Pending) -> Result<Contract, Failure> {
        use Family::{FramePending, Resume};
        use Scene::Arrival;
        match (self.route, pending, self.scene, self.end) {
            (Route::FrameOfWork, Choice | Write, Some(Arrival), Some(Finished))
            | (GameFrame, Write, Some(Arrival), Some(First)) => {
                Ok(Contract::preserved(FramePending, Nothing))
            }
            (FinishWrite, Write, None, None) => Ok(Contract::new(
                Resume,
                Completed,
                Some(State::StoredPairCommitted),
            )),
            (EndFrame | GameFrame, Write, _, Some(Finished)) => Ok(Contract::new(
                Resume,
                Nothing,
                Some(State::StoredPairCommitted),
            )),
            (GameFrame, Write, None, Some(First)) => Ok(Contract::preserved(Resume, Nothing)),
            _ => Err(Failure::IncompatiblePendingRoute),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    Encoding,
    Bindings,
    WriteStart,
    WriteOrder,
    GameOrder,
    FrameStart,
    FrameOrder,
    FramePending,
    Resume,
}

fn check(row: &Row, case: Case) -> Result<Family, Failure> {
    let Contract {
        family,
        result,
        state,
    } = case.contract()?;
    assert_eq!(row.result, result, "{case:?}");
    assert_eq!(row.state, state);
    assert_eq!(
        row.image,
        if matches!(state, Some(State::Preserved | State::ChoiceCompleted)) {
            Some(Image::Preserved)
        } else {
            None
        }
    );
    assert_eq!(
        row.retry,
        if result == Outcome::UnencodableStart
            && case.active.is_none()
            && case.route != Route::Encode
        {
            Some(Retry::FreshSuccess)
        } else {
            None
        }
    );
    assert_eq!(
        row.payload,
        match (case.route, result) {
            (Route::Encode, Outcome::Encoded) => Some(Payload::Full),
            (Route::Encode, _) => Some(Payload::Absent),
            _ => None,
        }
    );
    Ok(family)
}
fn distinct<T: Ord>(values: Vec<T>) -> BTreeSet<T> {
    let count = values.len();
    let unique: BTreeSet<T> = values.into_iter().collect();
    assert_eq!(count, unique.len());
    unique
}
fn check_group(group: &[RowCase<'_>]) -> Result<BTreeSet<Family>, Failure> {
    let set = group
        .iter()
        .map(|item| check(item.row, item.case))
        .collect::<Result<BTreeSet<Family>, Failure>>()?;
    assert_eq!(set.len(), 1);
    Ok(set)
}
pub(crate) fn validate(vectors: &NonEmpty<Vector>) -> Result<(), Failure> {
    let legacy = distinct(
        vectors
            .iter()
            .filter(|v| !matches!(v.action, Action::Storage(_) | Action::Boundary(_)))
            .map(|v| &v.id)
            .collect(),
    );
    assert_eq!(legacy.len(), 43);
    let groups = vectors
        .iter()
        .filter_map(|v| match &v.action {
            Action::Boundary(group) => Some(group.cases()),
            Action::Storage(_) | Action::Work(_) | Action::Single(..) | Action::Observed { .. } => {
                None
            }
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let families = groups
        .iter()
        .map(Vec::as_slice)
        .map(check_group)
        .collect::<Result<Vec<_>, Failure>>()?;
    assert_eq!(distinct(families).len(), 9);
    let cases = distinct(groups.into_iter().flatten().map(|item| item.case).collect());
    assert_eq!(cases.len(), 130);
    assert_eq!(
        cases.iter().filter(|case| case.is_integration()).count(),
        53
    );
    Ok(())
}
fn slot(word: u16, mirror: [u16; 2]) -> SlotSpec {
    SlotSpec {
        words: Some(Vec::from([word])),
        primary: Some([word, !word]),
        mirror: Some(mirror),
        run: None,
    }
}
pub(crate) fn setup() -> Setup {
    Setup {
        slot: Some(SlotLabel::B),
        slot_a: Some(slot(11, [1, 2])),
        slot_b: Some(slot(22, [3, 4])),
        slot_c: Some(slot(33, [5, 6])),
        mark: Some(MarkName::Other),
        selection: Some([1, 65534]),
        retained_fill: Some(165),
        spare_word: Some(4660),
        run: Some(RunFields {
            energy: Some(42),
            capacity: Some(99),
            ..RunFields::default()
        }),
        live_map: None,
        working: None,
        changed_after_checkpoint: None,
    }
}

type Owner = SaveFiles<Fixture>;
const SLOT: Slot = Slot::Second;
const RAW: u16 = 4096;
fn selected<T: PartialEq + Copy>(
    key: T,
    target: T,
    value: Binding,
    replacement: Binding,
) -> Binding {
    if key == target { replacement } else { value }
}
impl Input {
    fn binding(self, field: Field, default: ControllerButton) -> Binding {
        match self {
            Start(at) => selected(
                at,
                field,
                Binding::Button(default),
                Binding::Button(ControllerButton::Start),
            ),
            Assigned(Kind::Raw, at) => selected(
                at,
                field,
                Binding::Button(default),
                Binding::Unrecognized(OpaqueValue::Word(RAW)),
            ),
            Assigned(Kind::Valid, _) | Valid | Missing => Binding::Button(default),
        }
    }
    fn apply(self, run: RunSnapshot) -> RunSnapshot {
        let profile = run.profile;
        let shoot = self.binding(Field::Shoot, ControllerButton::X);
        let up = self.binding(Field::Up, ControllerButton::Up);
        let controls = profile
            .controls
            .map(|key, value| selected(key, Control::Shoot, value, shoot));
        let directions = profile
            .directions
            .map(|key, value| selected(key, MoveDirection::Up, value, up));
        RunSnapshot {
            profile: PlayerProfile {
                controls,
                directions,
                ..profile
            },
            ..run
        }
    }
    fn payload(self, destination: u16, area: u16) -> Result<EncodedRun, Failure> {
        if matches!(self, Start(_)) {
            return Err(Failure::StartPayload);
        }
        let shoot = if self == Assigned(Kind::Raw, Field::Shoot) {
            RAW
        } else {
            1
        };
        let up = if self == Assigned(Kind::Raw, Field::Up) {
            RAW
        } else {
            2
        };
        Ok(payload_of(Vec::from([
            42,
            99,
            destination,
            area,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            shoot,
            up,
        ])))
    }
}
fn compare(owner: &Owner, expected: &SaveFilesState) {
    assert_eq!(
        Fixture::image(&setup().render(owner.rules, &owner.state.cartridge)),
        Fixture::image(&setup().render(owner.rules, &expected.cartridge))
    );
    assert_eq!(&owner.state, expected);
}

fn replace_record(
    state: SaveFilesState,
    record: &SlotRecord,
    pending: PendingAction,
) -> SaveFilesState {
    let slots = state
        .cartridge
        .slots
        .map(|key, old| if key == SLOT { record.clone() } else { old });
    SaveFilesState {
        cartridge: Cartridge {
            slots,
            ..state.cartridge
        },
        pending,
        ..state
    }
}
fn committed(state: SaveFilesState, record: SlotRecord, pair: CheckValue) -> SaveFilesState {
    replace_record(
        state,
        &SlotRecord {
            primary: RetainedCheck::Complete(pair),
            mirror: RetainedCheck::Complete(pair),
            ..record
        },
        PendingAction::Idle,
    )
}
fn published(state: SaveFilesState, input: Input, end: End) -> Result<SaveFilesState, Failure> {
    let payload = input.payload(fixture::CERES_ARRIVAL, fixture::CERES)?;
    let sum = payload
        .as_slice()
        .iter()
        .copied()
        .fold(0u16, u16::wrapping_add);
    let pair = CheckValue(sum);
    let record = SlotRecord {
        payload: Fixture::admit(&payload),
        ..state.cartridge.slots[SLOT].clone()
    };
    Ok(match end {
        First => replace_record(
            state,
            &record,
            PendingAction::Write {
                slot: SLOT,
                check: pair,
            },
        ),
        Finished => committed(state, record, pair),
    })
}
fn direct(owner: &mut Owner, run: &RunSnapshot, stage: WriteStage) -> Result<(), Refusal> {
    owner.write_file(
        SaveCut::CeresArrival,
        LiveRun {
            snapshot: run,
            explored: &fixture::map_with(0),
        },
        stage,
    )
}

fn prepare(base: &Owner, pending: Option<Pending>) -> Result<Owner, Failure> {
    if matches!(pending, None | Some(Pending::Idle)) {
        return Ok(base.clone());
    }
    let mut owner = base.clone();
    match pending {
        Some(Pending::Choice) => {
            let _ = owner.menu_files().map_err(|_| Failure::MenuRefused)?;
            let _ = owner
                .choose_file(SLOT, ChoiceStage::SelectionWritten)
                .map_err(|_| Failure::ChoiceRefused)?;
        }
        Some(Pending::Write) => {
            direct(
                &mut owner,
                base.state.run.as_ref().ok_or(Failure::MissingBaseRun)?,
                WriteStage::PayloadWritten,
            )
            .map_err(|_| Failure::InitialWriteRefused)?;
            compare(
                &owner,
                &published(base.state.clone(), Input::Valid, End::First)?,
            );
        }
        _ => {}
    }
    let expected = owner.state.clone();
    let saved = restored(owner);
    compare(&saved, &expected);
    Ok(saved)
}

impl Case {
    fn is_integration(self) -> bool {
        matches!(self.route, Route::GameFrame | Route::GameDirect)
    }
    fn invoke(
        self,
        owner: &mut Owner,
        run: &RunSnapshot,
    ) -> Result<Result<SaveWork, Refusal>, Failure> {
        let frame = match self.scene {
            Some(Scene::Arrival) => FrameOfWork::Arrival,
            None => FrameOfWork::Flight(FlightFrame::HandsOn),
        };
        Ok(match self.route {
            FinishWrite => owner.continue_write().map(|()| SaveWork::Nothing),
            Direct => {
                let stage = match self.end.ok_or(Failure::MissingStage)? {
                    First => WriteStage::PayloadWritten,
                    Finished => WriteStage::ChecksWritten,
                };
                direct(owner, run, stage).map(|()| SaveWork::Nothing)
            }
            EndFrame => {
                let end = match self.end.ok_or(Failure::MissingEnd)? {
                    First => SaveFrameEnd::FirstMilestone,
                    Finished => SaveFrameEnd::Finished,
                };
                owner.end_frame(frame, end)
            }
            Route::FrameOfWork => owner.frame_of_work(frame),
            Encode | GameDirect | GameFrame => Err(Failure::UnexpectedWriter)?,
        })
    }
    fn success(self, owner: &mut Owner, run: &RunSnapshot, input: Input) -> Result<(), Failure> {
        let end = self.end.ok_or(Failure::MissingEnd)?;
        let expected = published(owner.state.clone(), input, end)?;
        let work = match (self.route, end) {
            (Direct, _) => SaveWork::Nothing,
            (_, First) => SaveWork::PayloadWritten,
            (_, Finished) => SaveWork::Saved,
        };
        assert_eq!(self.invoke(owner, run)?, Ok(work));
        compare(owner, &expected);
        Ok(())
    }
    fn entering(self, base: &Owner, run: &RunSnapshot) -> Result<Owner, Failure> {
        let owner = prepare(base, self.pending)?;
        let mut state = SaveFilesState {
            active: match self.active {
                Some(Active::None) => None,
                None => owner.state.active,
            },
            run: match self.run {
                Some(Run::MissingRun) => None,
                None => owner.state.run,
            },
            ..owner.state
        };
        if self.run.is_none() && self.route != Direct {
            state.hold_run(run.clone());
        }
        Ok(SaveFiles::new(owner.rules, state))
    }
    fn check_encode(self, row: &Row, base: &Owner, run: &RunSnapshot) -> Result<(), Failure> {
        let expected = match row.payload.ok_or(Failure::MissingPayload)? {
            Payload::Full => Ok(self.input.payload(fixture::INTRO, fixture::CRATERIA)?),
            Payload::Absent => Err(ControllerButton::Start),
        };
        assert_eq!(base.rules.encode(run), expected);
        assert_eq!(
            base.rules.project(run),
            expected.map(|words| Fixture::admit(&words))
        );
        Ok(())
    }
    fn execute(self, row: &Row, base: &Owner) -> Result<(), Failure> {
        let valid = base.state.run.as_ref().ok_or(Failure::MissingBaseRun)?;
        let run = self.input.apply(valid.clone());
        if self.route == Encode {
            return self.check_encode(row, base, &run);
        }
        let mut owner = self.entering(base, &run)?;
        if row.result == Written {
            return self.success(&mut owner, &run, self.input);
        }
        let before = owner.state.clone();
        assert_eq!(self.invoke(&mut owner, &run)?, row.result.writer_result()?);
        let expected = match row.state.ok_or(Failure::MissingState)? {
            State::Preserved => before,
            State::ChoiceCompleted => loaded_choice(before),
            State::StoredPairCommitted => {
                check_fresh(base, valid, &run, &owner)?;
                published(before, Valid, Finished)?
            }
        };
        compare(&owner, &expected);
        if row.retry.is_none() {
            return Ok(());
        }
        let mut fresh = SaveFiles::new(base.rules, expected);
        if self.route != Direct {
            owner.state.hold_run(valid.clone());
            fresh.state.hold_run(valid.clone());
        }
        self.success(&mut owner, valid, Valid)?;
        self.success(&mut fresh, valid, Valid)?;
        compare(&owner, &fresh.state);
        Ok(())
    }
}
impl Outcome {
    fn writer_result(self) -> Result<Result<SaveWork, Refusal>, Failure> {
        Ok(match self {
            UnencodableStart => Err(Refusal::UnencodableButton(ControllerButton::Start)),
            ActionPending => Err(Refusal::ActionPending),
            NoActiveSlot => Err(Refusal::NoActiveSlot),
            NoRunStarted => Err(Refusal::NoRunStarted),
            Nothing | Completed => Ok(SaveWork::Nothing),
            Encoded | Written => Err(Failure::UnexpectedWriterResult)?,
        })
    }
}
fn loaded_choice(state: SaveFilesState) -> SaveFilesState {
    let loaded = state.cartridge.slots[SLOT].payload.run.clone();
    SaveFilesState {
        working: WorkingRun {
            profile: loaded.profile.clone(),
            maps: loaded.maps.clone(),
        },
        run: Some(loaded),
        pending: PendingAction::Idle,
        ..state
    }
}
fn check_fresh(
    base: &Owner,
    valid: &RunSnapshot,
    run: &RunSnapshot,
    owner: &Owner,
) -> Result<(), Failure> {
    let mut fresh = base.clone();
    assert_eq!(direct(&mut fresh, valid, WriteStage::ChecksWritten), Ok(()));
    let saved = fresh.state.run.clone().ok_or(Failure::MissingSavedRun)?;
    fresh.state.hold_run(RunSnapshot {
        profile: run.profile.clone(),
        ..saved
    });
    compare(owner, &fresh.state);
    Ok(())
}
struct RowCase<'a> {
    row: &'a Row,
    case: Case,
}
impl Group {
    pub(crate) fn run(&self, vector: &Vector) -> Result<(), Failure> {
        let base = started(&vector.setup)?;
        for RowCase { row, case } in self
            .cases()?
            .into_iter()
            .filter(|item| !item.case.is_integration())
        {
            case.execute(row, &base)?;
        }
        Ok(())
    }
    fn cases(&self) -> Result<Vec<RowCase<'_>>, Failure> {
        Ok(self
            .encoding_boundary
            .iter()
            .map(Row::row_cases)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .collect())
    }
}
fn started(setup: &Setup) -> Result<Owner, Failure> {
    let mut base = SaveFiles::new(Fixture::Bindings, setup.owner().state);
    base.state.activate(SLOT);
    let valid = Fixture::decode(&run_words(
        setup.run.as_ref().ok_or(Failure::MissingSetupRun)?,
    ));
    base.state.hold_run(Valid.apply(valid));
    Ok(base)
}
#[test]
fn pending_frame_end_is_independent_of_scene() -> Result<(), Failure> {
    let base = started(&setup())?;
    for pending in [Choice, Write] {
        let mut entering = prepare(&base, Some(pending))?;
        let run = entering
            .state
            .run
            .clone()
            .ok_or(Failure::MissingPendingRun)?;
        entering.state.hold_run(Start(Field::Up).apply(run));
        if pending == Write {
            let pair = CheckValue(1234);
            let record = entering.state.cartridge.slots[SLOT].clone();
            let expected = committed(entering.state.clone(), record, pair);
            let saved = SaveFiles::new(
                entering.rules,
                SaveFilesState {
                    pending: PendingAction::Write {
                        slot: SLOT,
                        check: pair,
                    },
                    ..entering.state
                },
            );
            check_scenes(saved, &expected);
        } else {
            let mut expected = entering.clone();
            let _ = expected
                .continue_choice()
                .map_err(|_| Failure::ChoiceContinuationRefused)?;
            check_scenes(entering, &expected.state);
        }
    }
    Ok(())
}
fn check_scenes(entering: Owner, expected: &SaveFilesState) {
    let text = toml::to_string(&entering.state).unwrap();
    let prior = entering.state.clone();
    let rules = entering.rules;
    drop(entering);
    for frame in [
        FrameOfWork::Flight(FlightFrame::HandsOn),
        FrameOfWork::Arrival,
    ] {
        let mut owner = SaveFiles::new(rules, toml::from_str(&text).unwrap());
        compare(&owner, &prior);
        assert_eq!(
            owner.end_frame(frame, SaveFrameEnd::FirstMilestone),
            Ok(SaveWork::Nothing)
        );
        compare(&owner, &prior);
        assert_eq!(
            owner.end_frame(frame, SaveFrameEnd::Finished),
            Ok(SaveWork::Nothing)
        );
        compare(&owner, expected);
    }
}
