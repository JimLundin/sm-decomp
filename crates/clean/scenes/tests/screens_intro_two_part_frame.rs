#![cfg(test)]

use core::num::Wrapping;

use enum_map::EnumMap;
use render::Palette;
use scenes::intro::state::{
    Caret, CaretScript, ClickTurn, FadingColours, FightHide, FightVisibility, Glows, IntroStage,
    IntroState, PageScript, Pan, RoomTurnCheckpoint, ScriptPlace, StageWait, TextPlace,
};
use scenes::intro::{
    AdvancePress, DiscoveryReply, DiscoveryRequest, DissolveSets, EncounterReplies, FightReply,
    FlashbackRequest, FrameAwaitingReply, FrameInputs, HeldFrame, InterruptedIntroFrame,
    IntroContent, IntroEvent, IntroReport, Letter, RoomTurnAwaited, Rules, Script, ScriptContext,
    Shows, Step, TextTiles, begin_frame, step,
};
use serde::{Deserialize, Serialize};
use sound::{MusicHeard, MusicReply};
use types::Pair;
use types::program::{At, Frames, Program, StepIndex};

const NONE_WAITS: MusicReply = MusicReply {
    waiting: sound::MusicWaiting::Ready,
    set: None,
    track: MusicHeard::Silence,
};

const DISSOLVE_FROM: u16 = 127;

fn empty_script<Key>(_: Key) -> Script {
    Program(Vec::new())
}

fn page_script(page: PageScript) -> Script {
    match page {
        PageScript::Two => Program(Vec::from([
            Step::Show {
                shows: Shows::Nothing,
                hold: Frames::ONE,
            },
            Step::Show {
                shows: Shows::Text(Letter {
                    glyph: 'A',
                    at: TextPlace { column: 2, row: 3 },
                }),
                hold: Frames::new(4).unwrap(),
            },
            Step::End,
        ])),
        PageScript::Three => Program(Vec::from([Step::Show {
            shows: Shows::Nothing,
            hold: Frames::ONE,
        }])),
        PageScript::One | PageScript::Four | PageScript::Five | PageScript::Six => {
            empty_script(page)
        }
    }
}

fn caret_script(script: CaretScript) -> Script {
    match script {
        CaretScript::Steady => Program(Vec::from([
            Step::Show {
                shows: Shows::Nothing,
                hold: Frames::new(5).unwrap(),
            },
            Step::Goto(StepIndex(0)),
        ])),
        CaretScript::Blinking => empty_script(script),
    }
}

fn scene() -> IntroContent {
    let pages = EnumMap::from_fn(page_script);
    let caret = EnumMap::from_fn(caret_script);
    IntroContent {
        pages,
        eyes: EnumMap::from_fn(empty_script),
        baby: EnumMap::from_fn(empty_script),
        caret,
        full: Palette::BLACK,
        sets: EnumMap::from_array(std::array::repeat(DissolveSets {
            dims: Vec::new(),
            brightens: Vec::new(),
        })),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: Pair {
            x: Wrapping(8),
            y: Wrapping(16),
        },
    }
}

fn at(stage: IntroStage, dissolve: u16) -> IntroState {
    IntroState {
        stage,
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve,
        pan: Pan::AT_REST,
        height: 0,
        fight: FightVisibility::InFront,
        baby: None,
        page: None,
        eyes: None,
        caret: Some(Caret {
            place: Pair {
                x: Wrapping(8),
                y: Wrapping(16),
            },
            script: ScriptPlace::start(CaretScript::Steady),
        }),
        glows: Glows::none(),
        click: ClickTurn::Off,
        brightness: render::light::ScreenLight::FULL,
        fade: render::light::FadeCount::ZERO,
    }
}

fn requests(frame: &FrameAwaitingReply<'_>) -> Vec<FlashbackRequest> {
    frame.requests().collect()
}

fn text_updates(report: &IntroReport) -> Vec<TextTiles> {
    report
        .events
        .iter()
        .copied()
        .filter_map(text_tiles)
        .collect()
}

const fn text_tiles(event: IntroEvent) -> Option<TextTiles> {
    match event {
        IntroEvent::TextUpdates(tiles) => Some(tiles),
        IntroEvent::TextCleared
        | IntroEvent::Effect(_)
        | IntroEvent::EquipmentSet(_)
        | IntroEvent::Flashback(_)
        | IntroEvent::Discovery(_)
        | IntroEvent::PictureSelected(_)
        | IntroEvent::FlashingLightsBegin
        | IntroEvent::Layout(_) => None,
    }
}

const fn script(content: &IntroContent) -> ScriptContext<'_> {
    ScriptContext {
        content,
        rules: Rules::REFERENCE,
    }
}

fn two_part(state: &mut IntroState, scene: &IntroContent, fight: FightReply) -> IntroReport {
    begin_frame(state, AdvancePress::None, &NONE_WAITS, script(scene)).finish(EncounterReplies {
        fight,
        ..EncounterReplies::QUIET
    })
}

fn interrupt_pressed_frame(state: &mut IntroState, scene: &IntroContent) -> InterruptedIntroFrame {
    begin_frame(state, AdvancePress::Any, &NONE_WAITS, script(scene)).interrupt()
}

fn discovery_requests(report: &IntroReport) -> Vec<DiscoveryRequest> {
    report
        .events
        .iter()
        .copied()
        .filter_map(discovery_request)
        .collect()
}

const fn discovery_request(event: IntroEvent) -> Option<DiscoveryRequest> {
    match event {
        IntroEvent::Discovery(request) => Some(request),
        IntroEvent::TextCleared
        | IntroEvent::Effect(_)
        | IntroEvent::EquipmentSet(_)
        | IntroEvent::Flashback(_)
        | IntroEvent::PictureSelected(_)
        | IntroEvent::FlashingLightsBegin
        | IntroEvent::Layout(_)
        | IntroEvent::TextUpdates(_) => None,
    }
}

#[test]
fn a_cut_discovery_start_resumes_its_turn_once() {
    let scene = scene();
    let waiting = at(IntroStage::PageTwoWaits, u16::MAX);
    let mut whole = waiting.clone();
    let one = begin_frame(&mut whole, AdvancePress::Any, &NONE_WAITS, script(&scene))
        .finish(EncounterReplies::QUIET);

    let mut cut = waiting;
    let InterruptedIntroFrame {
        report: started,
        turn,
    } = interrupt_pressed_frame(&mut cut, &scene);
    assert_eq!(cut.stage, IntroStage::IntoDiscovery);
    assert_eq!(
        cut.caret.map(|caret| caret.script.cursor.at),
        Some(At::Before(StepIndex(0)))
    );
    assert_eq!(
        discovery_requests(&started),
        [DiscoveryRequest::StartDiscovery]
    );
    let resumed = turn.resume(&mut cut, script(&scene), EncounterReplies::QUIET);
    assert_eq!(cut, whole);
    assert_eq!(cut.dissolve, DISSOLVE_FROM);
    assert_eq!(discovery_requests(&resumed), []);
    assert_eq!(resumed.colours, None);
    let mut joined = started.events;
    joined.extend(resumed.events);
    assert_eq!(joined, one.events);
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCut {
    state: IntroState,
    turn: RoomTurnCheckpoint,
}

fn finish_restored_frame(stage: IntroStage, dissolve: u16, pressed: AdvancePress) -> FightHide {
    let scene = scene();
    let start = at(stage, dissolve);
    let mut whole = start.clone();
    let one = begin_frame(&mut whole, pressed, &NONE_WAITS, script(&scene))
        .finish(EncounterReplies::QUIET);

    let mut cut = start;
    let InterruptedIntroFrame {
        report: started,
        turn,
    } = begin_frame(&mut cut, pressed, &NONE_WAITS, script(&scene)).interrupt();
    let checkpoint = turn.checkpoint();
    let saved = toml::to_string(&SavedCut {
        state: cut,
        turn: checkpoint,
    })
    .expect("the cut saves");

    let SavedCut {
        mut state,
        turn: restored,
    } = toml::from_str(&saved).expect("the saved cut reads");
    assert_eq!(restored, checkpoint);
    let resumed = RoomTurnAwaited::restore(restored).resume(
        &mut state,
        script(&scene),
        EncounterReplies::QUIET,
    );
    assert_eq!(state, whole);
    let mut joined = started.events;
    joined.extend(resumed.events);
    assert_eq!(joined, one.events);
    checkpoint.hide
}

#[test]
fn a_saved_discovery_start_restores_its_turn() {
    let hide = finish_restored_frame(IntroStage::PageTwoWaits, u16::MAX, AdvancePress::Any);
    assert_eq!(hide, FightHide::NotAsked);
}

#[test]
fn a_saved_cut_keeps_the_hide_it_asked_for() {
    let hide = finish_restored_frame(IntroStage::OutOfFight, 1, AdvancePress::None);
    assert_eq!(hide, FightHide::Asked);
}

#[test]
fn the_discovery_finish_is_handed_before_room_play_ends() {
    let scene = scene();
    let mut state = at(IntroStage::OutOfDiscovery, 1);
    let frame = begin_frame(&mut state, AdvancePress::None, &NONE_WAITS, script(&scene));
    let requests: Vec<DiscoveryRequest> = frame.discovery_requests().collect();
    assert_eq!(requests, [DiscoveryRequest::FinishDiscovery]);
    assert_eq!(frame.state().dissolve, 0);
    let _report = frame.finish(EncounterReplies::QUIET);
}

#[test]
fn the_eggs_cue_starts_page_three_on_the_next_finished_frame() {
    let scene = scene();
    let mut state = at(IntroStage::Discovery, u16::MAX);
    let report = begin_frame(&mut state, AdvancePress::None, &NONE_WAITS, script(&scene)).finish(
        EncounterReplies {
            discovery: DiscoveryReply::ReadyForPageThree,
            ..EncounterReplies::QUIET
        },
    );
    assert_eq!(state.stage, IntroStage::PageThreePending);
    assert_eq!(text_updates(&report), [TextTiles::Paused]);
    let fight_report = two_part(&mut state, &scene, FightReply::Fighting);
    assert_eq!(state.stage, IntroStage::OutOfDiscovery);
    assert_eq!(state.dissolve, DISSOLVE_FROM);
    assert_eq!(state.page.map(|page| page.script), Some(PageScript::Three));
    assert_eq!(text_updates(&fight_report), [TextTiles::Resumed]);
}

#[test]
fn the_press_hands_the_encounters_start_before_room_play() {
    let scene = scene();
    let mut state = at(IntroStage::PageOneWaits, 0);
    let frame = begin_frame(&mut state, AdvancePress::Any, &NONE_WAITS, script(&scene));
    assert_eq!(requests(&frame), [FlashbackRequest::StartZebesFight]);
    assert_eq!(frame.state().stage, IntroStage::IntoFight);
    assert_eq!(frame.state().fight, FightVisibility::InFront);
    let report = frame.finish(EncounterReplies::QUIET);
    assert_ne!(
        report
            .events
            .iter()
            .position(|seen| seen == &IntroEvent::Flashback(FlashbackRequest::StartZebesFight)),
        None
    );
}

#[test]
fn samus_takes_her_last_room_step_before_the_hide_lands() {
    let scene = scene();
    let mut state = at(IntroStage::OutOfFight, 1);
    let frame = begin_frame(&mut state, AdvancePress::None, &NONE_WAITS, script(&scene));
    assert_eq!(requests(&frame), [FlashbackRequest::HideFightSamusAndShots]);
    assert_eq!(frame.state().fight, FightVisibility::InFront);
    let report = frame.finish(EncounterReplies::QUIET);
    assert_eq!(state.fight, FightVisibility::Hidden);
    assert_ne!(
        report.events.iter().position(
            |seen| seen == &IntroEvent::Flashback(FlashbackRequest::HideFightSamusAndShots)
        ),
        None
    );
}

#[test]
fn the_rooms_return_starts_page_two_on_the_next_finished_frame() {
    let scene = scene();
    let mut state = at(IntroStage::Fight, u16::MAX);

    let frame = begin_frame(&mut state, AdvancePress::None, &NONE_WAITS, script(&scene));
    assert_eq!(requests(&frame), Vec::new());
    assert_eq!(frame.state().stage, IntroStage::Fight);
    let report = frame.finish(EncounterReplies {
        fight: FightReply::ReadyToReturn,
        ..EncounterReplies::QUIET
    });
    assert_eq!(state.stage, IntroStage::PageTwoPending);
    assert_eq!(state.page, None);
    assert_eq!(text_updates(&report), [TextTiles::Paused]);

    let next_frame = begin_frame(&mut state, AdvancePress::None, &NONE_WAITS, script(&scene));
    assert_eq!(next_frame.state().stage, IntroStage::OutOfFight);
    assert_eq!(next_frame.state().dissolve, DISSOLVE_FROM);
    let finished_report = next_frame.finish(EncounterReplies::QUIET);
    let page = state.page.expect("page 2 is placed");
    assert_eq!(page.script, PageScript::Two);
    assert_eq!(page.cursor.at, At::On(StepIndex(0)));
    assert_eq!(finished_report.typed, None);
    assert_eq!(text_updates(&finished_report), [TextTiles::Resumed]);

    let next_report = two_part(&mut state, &scene, FightReply::Fighting);
    assert_eq!(state.dissolve, DISSOLVE_FROM - 1);
    let typed = next_report.typed.expect("page 2's first letter");
    assert_eq!(typed.glyph, 'A');
}

#[test]
fn a_return_while_page_two_is_pending_changes_nothing_more() {
    let scene = scene();
    let mut early = at(IntroStage::Fight, u16::MAX);
    let _ = two_part(&mut early, &scene, FightReply::ReadyToReturn);
    let mut repeated = early.clone();
    let _ = two_part(&mut early, &scene, FightReply::Fighting);
    let _ = two_part(&mut repeated, &scene, FightReply::ReadyToReturn);
    assert_eq!(early, repeated);
}

#[test]
fn one_call_and_two_parts_agree_through_the_return() {
    let scene = scene();
    let mut whole = at(IntroStage::Fight, u16::MAX);
    let mut parts = whole.clone();
    let replies = [
        FightReply::Fighting,
        FightReply::ReadyToReturn,
        FightReply::Fighting,
        FightReply::Fighting,
    ];
    for fight in replies {
        let inputs = FrameInputs {
            pressed: AdvancePress::None,
            music: NONE_WAITS,
            encounters: EncounterReplies {
                fight,
                ..EncounterReplies::QUIET
            },
        };
        let one = step(&mut whole, &inputs, &scene, Rules::REFERENCE);
        let two = two_part(&mut parts, &scene, fight);
        assert_eq!(one, two);
        assert_eq!(whole, parts);
    }
}

#[test]
fn a_held_frame_finishes_as_one_whole_frame() {
    let scene = scene();
    for (stage, dissolve, pressed) in [
        (IntroStage::PageTwoWaits, u16::MAX, AdvancePress::Any),
        (IntroStage::OutOfFight, 1, AdvancePress::None),
        (IntroStage::PageTwoPending, 0, AdvancePress::None),
    ] {
        let mut whole = at(stage, dissolve);
        let mut held = whole.clone();
        let one = begin_frame(&mut whole, pressed, &NONE_WAITS, script(&scene))
            .finish(EncounterReplies::QUIET);
        let frame = begin_frame(&mut held, pressed, &NONE_WAITS, script(&scene)).hold();
        let saved = toml::to_string(&frame).expect("the held frame saves");
        let restored_frame: HeldFrame = toml::from_str(&saved).expect("the held frame reads");
        let finished = restored_frame.finish(&mut held, script(&scene), EncounterReplies::QUIET);
        assert_eq!(held, whole);
        assert_eq!(finished, one);
    }
}
