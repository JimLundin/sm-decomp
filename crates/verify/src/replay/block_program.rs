#![cfg(test)]

use core::cmp::Ordering;
use import::rom::{Lorom, Rom, RomAddress};
use tilemap::{
    Direction, DoorExits, Frame, Line, Meeting, OtherParts, Place, Places, Report, Request,
    RoomCells, RoomContent, Rules, Run, SCREEN_COUNT, Screens, ScreensSize, State, View,
};
use types::room_cell::{CellKind, Mark, ReactionName, RoomCell};
use types::{Cell, Heading, Pair, ScreenKind, Way};

const CRUMBLE: &str = "crumble-1x1-regrows";
const AT: Cell = Pair { x: 1, y: 1 };
const BLOCK_BANK: u8 = 0x84;
const CRUMBLE_HEADER: u16 = 0xd044;
const CRUMBLE_WHOLE_LOOK: u16 = 0xce4d;

fn source_word(rom: Lorom<'_>, at: u16) -> u16 {
    let bytes = rom.read(RomAddress::new(BLOCK_BANK, at), 2).unwrap();
    u16::from_le_bytes(bytes.try_into().unwrap())
}

fn source_look(rom: Lorom<'_>, at: u16) -> types::Look {
    let word = source_word(rom, at);
    data::level::cell::look(data::level::Tile::from_word(word)).unwrap()
}

struct NativeShow {
    turn: usize,
    until: usize,
    look: types::Look,
}

fn native_show_looks(rom: Lorom<'_>) -> Vec<NativeShow> {
    let first = source_word(rom, CRUMBLE_HEADER + 2).checked_add(3).unwrap();
    let shows: Vec<NativeShow> = (first..)
        .step_by(4)
        .take(7)
        .scan(4_usize, |turn, at| Some(native_show(rom, at, turn)))
        .collect();
    assert_eq!(shows.last().map(|show| show.until), Some(50));
    shows
}

fn native_show(rom: Lorom<'_>, at: u16, turn: &mut usize) -> NativeShow {
    let hold = source_word(rom, at);
    assert_ne!(hold, 0);
    assert_ne!(hold.cmp(&32767), Ordering::Greater);
    let pattern = source_word(rom, at.checked_add(2).unwrap());
    assert!(source_word(rom, pattern) == 1, "expected a one-cell draw");
    let look = source_look(rom, pattern.checked_add(2).unwrap());
    let until = turn.checked_add(usize::from(hold)).unwrap();
    NativeShow {
        turn: std::mem::replace(turn, until),
        until,
        look,
    }
}

struct HeldCell {
    kind: CellKind,
    look: types::Look,
}

fn held_cell(
    turn: usize,
    shows: &[NativeShow],
    whole_look: types::Look,
    stock: CellKind,
) -> HeldCell {
    match (
        turn.cmp(&50),
        shows.iter().rev().find(|show| show.turn <= turn),
    ) {
        (std::cmp::Ordering::Less, Some(show)) => HeldCell {
            kind: CellKind::Air,
            look: show.look,
        },
        (std::cmp::Ordering::Less, None) => HeldCell {
            kind: CellKind::Solid,
            look: whole_look,
        },
        (std::cmp::Ordering::Equal | std::cmp::Ordering::Greater, _) => HeldCell {
            kind: stock,
            look: whole_look,
        },
    }
}

fn one_cell_draw(report: &Report, look: types::Look) {
    assert_eq!(report.written, [AT]);
    let expected = Line {
        first: AT,
        direction: Direction::Across,
        looks: Vec::from([look]),
    };
    assert!(report.drawn == [expected], "the cell draws its native look");
}

#[test]
#[ignore = "pinned player ROM"]
fn native_block_import_runs_to_retirement() {
    let path = std::env::var_os("SM_ROM").unwrap();
    let rom = Rom::new(std::fs::read(path).unwrap()).unwrap();
    let reactions = &crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .rooms
        .reactions;
    let content = crumble_content(reactions);
    let stock = crateria_stock(reactions);
    let cells = blank_between(&stock);
    let mut state = one_open_screen(cells);
    let start = [Request::Meets {
        cell: AT,
        meeting: Meeting::Touch(Way::Move(Heading::Down)),
    }];
    let others = OtherParts {
        transfers_before: 0,
        draws: Vec::new(),
    };
    let shows = native_show_looks(rom.lorom());
    let whole_look = source_look(rom.lorom(), CRUMBLE_WHOLE_LOOK);
    for turn in 1..=51 {
        let report = step_still(
            &mut state,
            &content,
            &others,
            if turn == 1 { &start } else { &[] },
        );
        assert_draw(&report, turn, &shows, whole_look);
        assert_held(
            state.cells.get(AT).unwrap(),
            held_cell(turn, &shows, whole_look, stock.kind),
            &stock,
            turn,
        );
        let place = state.places.iter().next_back().expect("the last place");
        assert_place(place, turn, &shows);
        assert_sounds(&report, turn);
    }
}

fn step_still(
    state: &mut State,
    content: &RoomContent,
    others: &OtherParts,
    requests: &[Request],
) -> Report {
    state
        .step(
            &Rules::default(),
            content,
            Frame {
                requests: requests.to_vec(),
                moving: types::Set::default(),
                run: Run::Runs,
                view: View(Pair { x: 0, y: 0 }),
                others: others.clone(),
            },
        )
        .unwrap()
}

fn crumble_content(reactions: &data::blocks::Reactions) -> RoomContent {
    let reaction = reactions.get(reactions.named(CRUMBLE).unwrap()).unwrap();
    RoomContent {
        reactions: [(ReactionName(CRUMBLE.into()), reaction.rows.clone())].into(),
        doors: DoorExits::empty(),
    }
}

fn crateria_stock(reactions: &data::blocks::Reactions) -> RoomCell {
    reactions
        .room_cell(
            data::level::Block::new(0xb000, 0),
            data::room::Area::Crateria,
            None,
        )
        .unwrap()
}

fn assert_held(
    loaded_cell: &RoomCell,
    HeldCell { kind, look }: HeldCell,
    stock: &RoomCell,
    turn: usize,
) {
    assert!(
        loaded_cell.kind == kind && loaded_cell.look == look && loaded_cell.mark == stock.mark,
        "cell at turn {turn}"
    );
    assert_ne!(reacting(&loaded_cell.mark), None);
}

const fn reacting(mark: &Mark) -> Option<&types::room_cell::ReactingMark> {
    match mark {
        Mark::Reacting(reacting) => Some(reacting),
        Mark::Number(_) | Mark::Door(_) | Mark::Slope(_) | Mark::Reach(_) => None,
    }
}

fn blank_between(stock: &RoomCell) -> RoomCells {
    let blank = RoomCell {
        look: types::Look::default(),
        ..stock.clone()
    };
    RoomCells::new(
        3,
        std::iter::repeat_n(stock.clone(), 4)
            .chain([blank])
            .chain(std::iter::repeat_n(stock.clone(), 4))
            .collect(),
    )
    .unwrap()
}

fn one_open_screen(cells: RoomCells) -> State {
    State {
        cells,
        places: Places::default(),
        screens: Screens {
            size: ScreensSize::new(1, 1).unwrap(),
            kinds: [ScreenKind::Open; SCREEN_COUNT],
        },
    }
}

fn assert_draw(report: &Report, turn: usize, shows: &[NativeShow], whole_look: types::Look) {
    match (shows.iter().find(|show| show.turn == turn), turn) {
        (Some(show), _) => one_cell_draw(report, show.look),
        (None, 50) => one_cell_draw(report, whole_look),
        (None, _) => {
            assert_eq!(report.written.len(), 0, "{turn}");
            assert_eq!(report.drawn.len(), 0, "{turn}");
        }
    }
}

fn assert_sounds(report: &Report, turn: usize) {
    if turn == 4 {
        assert_eq!(
            report.sounds,
            [sound::EffectOffer::usual(sound::CueId::BlockCrumbles)]
        );
    } else {
        assert_eq!(report.sounds.len(), 0, "{turn}");
    }
}

fn assert_place(place: &Place, turn: usize, shows: &[NativeShow]) {
    if turn == 51 {
        assert_eq!(place, &Place::Free);
    } else {
        assert_running(place, turn, shows);
    }
}

const fn running_of(place: &Place) -> Option<&tilemap::Running> {
    match place {
        Place::Running(running) => Some(running),
        Place::Free | Place::Scroll(_) | Place::OtherPart | Place::HeldUntilRun => None,
    }
}

fn assert_running(place: &Place, turn: usize, shows: &[NativeShow]) {
    let found = running_of(place);
    assert_ne!(found, None, "no running place at turn {turn}");
    let running = found.unwrap();
    let next = shows
        .iter()
        .map(|show| show.turn)
        .chain([50, 51])
        .find(|&cut| cut > turn)
        .unwrap();
    assert_eq!(
        usize::from(running.cursor.hold.get()),
        next.checked_sub(turn).unwrap(),
        "{turn}"
    );
}
