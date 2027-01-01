use super::*;
use save_files::SaveFrameEnd;
use std::collections::BTreeSet;
use types::save_files::Control;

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
enum Active {
    #[serde(rename = "none")]
    None,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Group {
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
        None => vec![None],
        Some(items) => items.iter().copied().map(Some).collect(),
    }
}

impl Row {
    fn cases(&self) -> Vec<Case> {
        let inputs: Vec<_> = match (&self.start_at, &self.binding, &self.binding_at, self.run) {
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
                vec![Input::Valid]
            }
            (None, None, None, Some(Run::MissingRun)) => vec![Input::Missing],
            _ => panic!("incompatible binding fields"),
        };
        inputs
            .into_iter()
            .flat_map(|input| self.expand(input))
            .collect()
    }
    fn expand(&self, input: Input) -> Vec<Case> {
        let mut cases = Vec::new();
        for end in axis(self.end.as_ref()) {
            cases.extend(axis(self.pending.as_ref()).into_iter().map(|pending| Case {
                route: self.route,
                input,
                end,
                pending,
                active: self.active,
                run: self.run,
                scene: self.scene,
            }));
        }
        cases
    }
}

impl Case {
    fn contract(self) -> (Family, Outcome, Option<State>) {
        use End::*;
        use Family::*;
        use Input::*;
        use Outcome::*;
        use Pending::*;
        use Route::*;
        let preserved = Some(State::Preserved);
        let hand_end = matches!(self.end, Some(Finished))
            || (self.route != FrameOfWork && self.end == Some(First));
        let writer = matches!(
            self.route,
            Direct | GameDirect | EndFrame | GameFrame | FrameOfWork
        );
        let game = self.route == GameDirect;
        match (
            self.route,
            self.input,
            self.active.is_some(),
            self.pending,
            self.scene.is_some(),
            self.end,
        ) {
            (Encode, Start(_), false, None, false, None) => (Encoding, UnencodableStart, None),
            (Encode, Assigned(..), false, None, false, None) => (Bindings, Encoded, None),
            (_, Assigned(..), false, None, false, _) if writer && hand_end => {
                (Bindings, Written, None)
            }
            (Direct, Valid, false, None, false, Some(Finished)) => (WriteOrder, Written, None),
            (Direct | GameDirect, Start(_), false, None, false, Some(_)) => (
                if game { GameOrder } else { WriteStart },
                UnencodableStart,
                preserved,
            ),
            (
                Direct | GameDirect,
                Start(_),
                true,
                p @ (None | Some(Choice | Write)),
                false,
                Some(_),
            ) => (
                if game { GameOrder } else { WriteOrder },
                if game {
                    UnencodableStart
                } else if p.is_some() {
                    ActionPending
                } else {
                    NoActiveSlot
                },
                preserved,
            ),
            (EndFrame | GameFrame | FrameOfWork, Start(_), true, None, false, _) if hand_end => {
                (FrameOrder, NoActiveSlot, preserved)
            }
            (EndFrame | GameFrame | FrameOfWork, Start(_), false, None, false, _) if hand_end => {
                (FrameStart, UnencodableStart, preserved)
            }
            (EndFrame | GameFrame, Missing, true, None, false, Some(_))
            | (FrameOfWork, Missing, true, Some(_), false, Some(Finished)) => {
                (FrameOrder, NoRunStarted, preserved)
            }
            (FrameOfWork, Start(_), true, Some(Choice | Write), false, Some(Finished)) => {
                (FrameOrder, ActionPending, preserved)
            }
            (EndFrame | GameFrame, Missing, true, Some(Choice | Write), false, Some(First))
            | (FrameOfWork, Start(_), false, Some(Choice | Write), true, Some(Finished))
            | (GameFrame, Start(_), false, Some(Write), true, Some(First)) => {
                (FramePending, Nothing, preserved)
            }
            (EndFrame | GameFrame, Missing, true, Some(Choice), false, Some(Finished)) => {
                (FramePending, Nothing, Some(State::ChoiceCompleted))
            }
            (FinishWrite, Start(_), false, Some(Write), false, None) => {
                (Resume, Completed, Some(State::StoredPairCommitted))
            }
            (EndFrame | GameFrame, Start(_), false, Some(Write), _, Some(Finished)) => {
                (Resume, Nothing, Some(State::StoredPairCommitted))
            }
            (GameFrame, Start(_), false, Some(Write), false, Some(First)) => {
                (Resume, Nothing, preserved)
            }
            _ => panic!("incompatible case {self:?}"),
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

fn check(row: &Row, case: Case) -> Family {
    let (family, result, state) = case.contract();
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
    family
}

pub(super) fn validate(vectors: &NonEmpty<Vector>) {
    let mut groups = BTreeSet::new();
    let mut cases = BTreeSet::new();
    let mut legacy = BTreeSet::new();
    for vector in vectors {
        let Action::Boundary(group) = &vector.action else {
            assert!(legacy.insert(&vector.id));
            continue;
        };
        let mut families = BTreeSet::new();
        for (row, case) in group.cases() {
            assert!(cases.insert(case), "duplicate {case:?}");
            let _ = families.insert(check(row, case));
        }
        assert_eq!(families.len(), 1);
        assert!(groups.insert(families));
    }
    assert_eq!(legacy.len(), 43);
    assert_eq!(groups.len(), 9);
    assert_eq!(cases.len(), 130);
    assert_eq!(cases.iter().filter(|case| case.integration()).count(), 53);
}

pub(super) fn setup() -> Setup {
    let slot = |word: u16, mirror| {
        Some(SlotSpec {
            words: Some(vec![word]),
            primary: Some([word, !word]),
            mirror: Some(mirror),
            run: None,
        })
    };
    Setup {
        slot: Some(SlotLabel::B),
        slot_a: slot(11, [1, 2]),
        slot_b: slot(22, [3, 4]),
        slot_c: slot(33, [5, 6]),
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
impl Input {
    fn apply(self, run: &mut RunSnapshot) {
        let profile = &mut run.profile;
        profile.controls[Control::Shoot] = Binding::Button(ControllerButton::X);
        profile.directions[MoveDirection::Up] = Binding::Button(ControllerButton::Up);
        let (field, value) = match self {
            Self::Start(field) => (field, Binding::Button(ControllerButton::Start)),
            Self::Assigned(Kind::Raw, field) => {
                (field, Binding::Unrecognized(OpaqueValue::Word(RAW)))
            }
            Self::Assigned(..) | Self::Valid | Self::Missing => return,
        };
        match field {
            Field::Shoot => profile.controls[Control::Shoot] = value,
            Field::Up => profile.directions[MoveDirection::Up] = value,
        }
    }
    fn payload(self, restart: (u16, u16)) -> EncodedRun {
        let (destination, area) = restart;
        let (shoot, up) = match self {
            Self::Assigned(Kind::Raw, Field::Shoot) => (RAW, 2),
            Self::Assigned(Kind::Raw, Field::Up) => (1, RAW),
            Self::Start(_) => panic!("Start has no payload"),
            Self::Assigned(..) | Self::Valid | Self::Missing => (1, 2),
        };
        payload_of(vec![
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
        ])
    }
}

fn compare(owner: &Owner, expected: &SaveFilesState) {
    assert_eq!(
        owner.format.image(&owner.state.cartridge),
        owner.format.image(&expected.cartridge)
    );
    assert_eq!(&owner.state, expected);
}

fn published(mut state: SaveFilesState, input: Input, end: End) -> SaveFilesState {
    let record = &mut state.cartridge.slots[SLOT];
    record.payload = input.payload((fixture::CERES_ARRIVAL, fixture::CERES));
    let sum = record
        .payload
        .as_slice()
        .iter()
        .copied()
        .fold(0u16, u16::wrapping_add);
    let pair = CheckPair {
        sum,
        complement: !sum,
    };
    match end {
        End::First => state.pending = PendingAction::Write { slot: SLOT, pair },
        End::Finished => {
            record.primary = pair;
            record.mirror = pair;
            state.pending = PendingAction::Idle;
        }
    }
    state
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

fn prepare(base: &Owner, pending: Option<Pending>) -> Owner {
    let mut owner = base.clone();
    match pending {
        Some(Pending::Choice) => {
            let _ = owner.menu_files().unwrap();
            let _ = owner
                .choose_file(SLOT, ChoiceStage::SelectionWritten)
                .unwrap();
        }
        Some(Pending::Write) => {
            direct(
                &mut owner,
                base.state.run.as_ref().unwrap(),
                WriteStage::PayloadWritten,
            )
            .unwrap();
            compare(
                &owner,
                &published(base.state.clone(), Input::Valid, End::First),
            );
        }
        _ => return owner,
    }
    let saved = restored(&owner);
    compare(&saved, &owner.state);
    saved
}

impl Case {
    fn integration(self) -> bool {
        matches!(self.route, Route::GameFrame | Route::GameDirect)
    }
    fn invoke(self, owner: &mut Owner, run: &RunSnapshot) -> Result<SaveWork, Refusal> {
        if self.route == Route::FinishWrite {
            return owner.continue_write().map(|()| SaveWork::Nothing);
        }
        let frame = if self.scene.is_some() {
            FrameOfWork::Arrival
        } else {
            FrameOfWork::Flight(FlightFrame::HandsOn)
        };
        let (stage, end) = match self.end.unwrap() {
            End::First => (WriteStage::PayloadWritten, SaveFrameEnd::FirstMilestone),
            End::Finished => (WriteStage::ChecksWritten, SaveFrameEnd::Finished),
        };
        match self.route {
            Route::Direct => direct(owner, run, stage).map(|()| SaveWork::Nothing),
            Route::EndFrame => owner.end_frame(frame, end),
            Route::FrameOfWork => owner.frame_of_work(frame),
            Route::Encode | Route::FinishWrite | Route::GameDirect | Route::GameFrame => {
                panic!("unexpected writer")
            }
        }
    }
    fn success(self, owner: &mut Owner, run: &RunSnapshot, input: Input) {
        let end = self.end.unwrap();
        let expected = published(owner.state.clone(), input, end);
        let work = match (self.route, end) {
            (Route::Direct, _) => SaveWork::Nothing,
            (_, End::First) => SaveWork::PayloadWritten,
            (_, End::Finished) => SaveWork::Saved,
        };
        assert_eq!(self.invoke(owner, run), Ok(work));
        compare(owner, &expected);
    }
    fn execute(self, row: &Row, base: &Owner) {
        let valid = base.state.run.as_ref().unwrap();
        let mut run = valid.clone();
        self.input.apply(&mut run);
        if self.route == Route::Encode {
            let expected = match row.payload.unwrap() {
                Payload::Full => Ok(self.input.payload((fixture::INTRO, fixture::CRATERIA))),
                Payload::Absent => Err(ControllerButton::Start),
            };
            assert_eq!(base.format.encode(&run), expected);
            return;
        }
        let mut owner = prepare(base, self.pending);
        if self.active.is_some() {
            owner.state.active = None;
        }
        if self.run.is_some() {
            owner.state.run = None;
        } else if self.route != Route::Direct {
            owner.state.hold_run(run.clone());
        }
        if row.result == Outcome::Written {
            return self.success(&mut owner, &run, self.input);
        }
        let mut expected = owner.state.clone();
        let result = match row.result {
            Outcome::UnencodableStart => Err(Refusal::UnencodableButton(ControllerButton::Start)),
            Outcome::ActionPending => Err(Refusal::ActionPending),
            Outcome::NoActiveSlot => Err(Refusal::NoActiveSlot),
            Outcome::NoRunStarted => Err(Refusal::NoRunStarted),
            Outcome::Nothing | Outcome::Completed => Ok(SaveWork::Nothing),
            Outcome::Encoded | Outcome::Written => panic!("unexpected writer result"),
        };
        assert_eq!(self.invoke(&mut owner, &run), result);
        match row.state.unwrap() {
            State::Preserved => {}
            State::ChoiceCompleted => {
                let loaded = base.format.decode(&expected.cartridge.slots[SLOT].payload);
                expected.working = WorkingRun {
                    profile: loaded.profile.clone(),
                    maps: loaded.maps.clone(),
                };
                expected.run = Some(loaded);
                expected.pending = PendingAction::Idle;
            }
            State::StoredPairCommitted => {
                expected = published(expected, Input::Valid, End::Finished);
                let mut fresh = base.clone();
                direct(&mut fresh, valid, WriteStage::ChecksWritten).unwrap();
                fresh.state.run.as_mut().unwrap().profile = run.profile.clone();
                compare(&owner, &fresh.state);
            }
        }
        compare(&owner, &expected);
        if row.retry.is_none() {
            return;
        }
        let mut fresh = SaveFiles::new(base.format, expected);
        if self.route != Route::Direct {
            owner.state.hold_run(valid.clone());
            fresh.state.hold_run(valid.clone());
        }
        self.success(&mut owner, valid, Input::Valid);
        self.success(&mut fresh, valid, Input::Valid);
        compare(&owner, &fresh.state);
    }
}

impl Group {
    pub(super) fn run(&self, vector: &Vector) {
        let base = started(&vector.setup);
        for (row, case) in self.cases().filter(|(_, case)| !case.integration()) {
            case.execute(row, &base);
        }
    }
    fn cases(&self) -> impl Iterator<Item = (&Row, Case)> {
        self.encoding_boundary
            .iter()
            .flat_map(|row| row.cases().into_iter().map(move |case| (row, case)))
    }
}

fn started(setup: &Setup) -> Owner {
    let mut base = setup.owner();
    base.format = Fixture::Bindings;
    base.state.activate(SLOT);
    let mut valid = base.format.decode(&run_words(setup.run.as_ref().unwrap()));
    Input::Valid.apply(&mut valid);
    base.state.hold_run(valid);
    base
}

#[test]
fn pending_frame_end_is_independent_of_scene() {
    let base = started(&setup());
    for pending in [Pending::Choice, Pending::Write] {
        let mut entering = prepare(&base, Some(pending));
        Input::Start(Field::Up).apply(entering.state.run.as_mut().unwrap());
        let mut expected = entering.clone();
        if pending == Pending::Write {
            let pair = CheckPair {
                sum: 1234,
                complement: !1234,
            };
            entering.state.pending = PendingAction::Write { slot: SLOT, pair };
            let record = &mut expected.state.cartridge.slots[SLOT];
            record.primary = pair;
            record.mirror = pair;
            expected.state.pending = PendingAction::Idle;
        } else {
            let _ = expected.continue_choice().unwrap();
        }
        check_scenes(&entering, &expected.state);
    }
}

fn check_scenes(entering: &Owner, expected: &SaveFilesState) {
    for frame in [
        FrameOfWork::Flight(FlightFrame::HandsOn),
        FrameOfWork::Arrival,
    ] {
        let mut owner = restored(entering);
        assert_eq!(
            owner.end_frame(frame, SaveFrameEnd::FirstMilestone),
            Ok(SaveWork::Nothing)
        );
        compare(&owner, &entering.state);
        assert_eq!(
            owner.end_frame(frame, SaveFrameEnd::Finished),
            Ok(SaveWork::Nothing)
        );
        compare(&owner, expected);
    }
}
