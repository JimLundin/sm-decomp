#![cfg(test)]

use flow::modes::{Admission, FirstWork, HandOn, Mode, ModeEnd, file_start_end, hand_on};
use render::light::FadeCount;
use scenes::file_select::{self, CopyAndClear, FileSelectStage, MenuItem, MenuPhase, MenuState};
use scenes::menu::FrameEnd;
use scenes::options::{FileStart, MenuBegins, WayOut, begin};
use serde::Deserialize;
use serde::de::IgnoredAny;
use types::file_select::Slot;
use types::options::FileBegins;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModesFile {
    vector: Vec<TakeVector>,
    #[serde(rename = "running_frame")]
    _running_frame: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    takes: Vec<Take>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Report {
    NoReport,
    #[serde(untagged)]
    End(ModeEnd),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Next {
    Unchanged,
    #[serde(untagged)]
    Owner(Mode),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Take {
    mode: Mode,
    report: Report,
    next: Next,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandoffsFile {
    hand_on: Vec<HandOnVector>,
    file_start: Vec<FileStartVector>,
    #[serde(rename = "display")]
    _display: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandOnVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    mode: Mode,
    report: ModeEnd,
    report_cut: u32,
    admission_cut: u32,
    first_work_cut: u32,
    to: Mode,
    #[serde(rename = "entry_kind")]
    _entry_kind: String,
    offered: toml::Value,
    received: toml::Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum MenuExit {
    NoReport,
    #[serde(untagged)]
    Offered(WayOut),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Target {
    Refused,
    #[serde(untagged)]
    Owner(Mode),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileStartVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    admitted_options: Option<bool>,
    route: Option<FileBegins>,
    menu_exit: MenuExit,
    report: Report,
    #[serde(rename = "at")]
    _at: String,
    to: Target,
    #[serde(rename = "entry_kind")]
    _entry_kind: Option<String>,
    #[serde(rename = "supported_entry")]
    _supported_entry: IgnoredAny,
    offered: Option<toml::Value>,
    received: Option<toml::Value>,
}

fn modes_file() -> ModesFile {
    toml::from_str(&vector_file::read("modes").expect("the modes vectors")).expect("modes")
}

fn handoffs_file() -> HandoffsFile {
    toml::from_str(&vector_file::read("flow-handoffs").expect("the hand-off vectors"))
        .expect("hand-offs")
}

fn next_owner(mode: Mode, report: Report) -> Next {
    let Report::End(end) = report else {
        return Next::Unchanged;
    };
    hand_on(mode, end, ()).map_or(Next::Unchanged, |hand_on| Next::Owner(hand_on.owner))
}

#[test]
fn every_take_selects_the_expected_owner() {
    for vector in modes_file().vector {
        let mut carried = None;
        for (index, take) in vector.takes.iter().enumerate() {
            if let Some(owner) = carried {
                assert_eq!(take.mode, owner, "{} take {index}: active owner", vector.id);
            }
            let next = next_owner(take.mode, take.report);
            assert_eq!(next, take.next, "{} take {index}: next", vector.id);
            carried = match next {
                Next::Owner(owner) => Some(owner),
                Next::Unchanged => None,
            };
        }
    }
}

fn following(cut: u32) -> u32 {
    cut.checked_add(1).expect("a following cut")
}

fn admission_cut(admission: Admission, report_cut: u32) -> u32 {
    match admission {
        Admission::ReportCut => report_cut,
        Admission::FollowingCut => following(report_cut),
    }
}

fn first_work_cut(first_work: FirstWork, report_cut: u32) -> u32 {
    match first_work {
        FirstWork::ReportCut => report_cut,
        FirstWork::FollowingCut | FirstWork::NextNewWork => following(report_cut),
    }
}

fn check_hand_on(vector: &HandOnVector, routed: &HandOn<toml::Value>) {
    let id = &vector.id;
    assert_eq!(routed.owner, vector.to, "{id}: owner");
    assert_eq!(routed.entry, vector.received, "{id}: received");
    assert_eq!(
        admission_cut(routed.opportunity.admission, vector.report_cut),
        vector.admission_cut,
        "{id}: admission cut"
    );
    assert_eq!(
        first_work_cut(routed.opportunity.first_work, vector.report_cut),
        vector.first_work_cut,
        "{id}: first work cut"
    );
}

#[test]
fn every_report_hands_on_its_entry_at_its_opportunity() {
    for vector in handoffs_file().hand_on {
        let routed = hand_on(vector.mode, vector.report, vector.offered.clone())
            .unwrap_or_else(|| panic!("{}: a hand-on", vector.id));
        check_hand_on(&vector, &routed);
    }
}

#[test]
fn the_landing_load_waits_for_new_work() {
    for vector in handoffs_file().hand_on {
        let routed = hand_on(vector.mode, vector.report, ()).expect("a hand-on");
        let waits = routed.opportunity.first_work == FirstWork::NextNewWork;
        assert_eq!(waits, vector.to == Mode::LandingLoad, "{}", vector.id);
    }
}

fn options_entry_stage() -> FileSelectStage {
    FileSelectStage::Menu(MenuState {
        phase: MenuPhase::Out(file_select::WayOut::OptionsBegin),
        cursor: MenuItem::File(Slot::First),
        copy_and_clear: CopyAndClear::Offered,
        fade_wait: FadeCount::ZERO,
    })
}

fn check_refused(vector: &FileStartVector) {
    let id = &vector.id;
    assert_eq!(vector.menu_exit, MenuExit::NoReport, "{id}: menu exit");
    assert_eq!(vector.report, Report::NoReport, "{id}: report");
    assert_eq!(vector.to, Target::Refused, "{id}: target");
    let stage = options_entry_stage();
    let begun = begin(stage, FileStart::NoWay, FrameEnd::NoneFinished);
    assert_eq!(begun, MenuBegins::NoWayToStart, "{id}: options admission");
}

fn check_routed(vector: &FileStartVector) {
    let id = &vector.id;
    let route = vector.route.expect("a route");
    let MenuExit::Offered(way_out) = vector.menu_exit else {
        panic!("{id}: a menu exit");
    };
    assert_eq!(way_out.file_begins(), Some(route), "{id}: menu exit");
    let end = file_start_end(route);
    assert_eq!(Report::End(end), vector.report, "{id}: report");
    let offered = vector.offered.clone().expect("an offered entry");
    let routed = hand_on(Mode::Options, end, offered).expect("a hand-on");
    assert_eq!(Target::Owner(routed.owner), vector.to, "{id}: owner");
    assert_eq!(Some(routed.entry), vector.received, "{id}: received");
    assert_eq!(routed.opportunity.admission, Admission::ReportCut, "{id}");
    assert_eq!(
        routed.opportunity.first_work,
        FirstWork::FollowingCut,
        "{id}"
    );
}

#[test]
fn every_file_start_routes_to_its_owner() {
    for vector in handoffs_file().file_start {
        if vector.admitted_options == Some(true) {
            check_routed(&vector);
        } else {
            check_refused(&vector);
        }
    }
}

#[test]
fn only_the_options_screen_starts_a_file() {
    let starts = [
        FileBegins::Intro,
        FileBegins::Escape,
        FileBegins::CeresArrival,
        FileBegins::InPlay,
    ];
    for begins in starts {
        let end = file_start_end(begins);
        assert!(hand_on(Mode::Options, end, ()).is_some(), "{begins:?}");
        assert!(hand_on(Mode::FileSelect, end, ()).is_none(), "{begins:?}");
    }
}

#[test]
fn a_menu_exit_that_leaves_for_no_file_starts_nothing() {
    assert_eq!(WayOut::FileSelectAgain.file_begins(), None);
    assert_eq!(WayOut::ControlsBegin.file_begins(), None);
}
