#![cfg(test)]

use import::rom::{Lorom, Rom, RomAddress};
use tilemap::{
    Direction, DoorExits, Frame, Line, Meeting, OtherParts, Place, Places, Report, Request,
    RoomCells, RoomContent, Rules, Run, SCREEN_COUNT, Screens, ScreensSize, State, View,
};
use types::room_cell::{CellKind, Mark, ReactionName};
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
    look: types::Look,
}

fn native_show_looks(rom: Lorom<'_>) -> Vec<NativeShow> {
    let mut at = source_word(rom, CRUMBLE_HEADER + 2).checked_add(3).unwrap();
    let mut turn = 4_usize;
    let mut shows = Vec::new();
    for _ in 0..7 {
        let hold = source_word(rom, at);
        assert!((1..=32767).contains(&hold));
        let pattern = source_word(rom, at.checked_add(2).unwrap());
        assert_eq!(source_word(rom, pattern), 1, "expected a one-cell draw");
        shows.push(NativeShow {
            turn,
            look: source_look(rom, pattern.checked_add(2).unwrap()),
        });
        turn = turn.checked_add(usize::from(hold)).unwrap();
        at = at.checked_add(4).unwrap();
    }
    assert_eq!(turn, 50);
    shows
}

fn one_cell_draw(report: &Report, look: types::Look) {
    assert_eq!(report.written, [AT]);
    let expected = Line {
        first: AT,
        direction: Direction::Across,
        looks: Vec::from([look]),
    };
    assert_eq!(report.drawn, [expected], "the cell draws its native look");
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
    let reaction = reactions.get(reactions.named(CRUMBLE).unwrap()).unwrap();
    let stock = reactions
        .room_cell(
            data::level::Block::new(0xb000, 0),
            data::room::Area::Crateria,
            None,
        )
        .unwrap();
    let mut cells =
        RoomCells::new(3, Vec::from_iter(std::iter::repeat_n(stock.clone(), 9))).unwrap();
    let cell = cells.get_mut(AT).unwrap();
    cell.look = types::Look::default();
    let content = RoomContent {
        reactions: [(ReactionName(CRUMBLE.into()), reaction.rows.clone())].into(),
        doors: DoorExits::empty(),
    };
    let mut state = State {
        cells,
        places: Places::default(),
        screens: Screens {
            size: ScreensSize::new(1, 1).unwrap(),
            kinds: [ScreenKind::Open; SCREEN_COUNT],
        },
    };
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
    let mut look = whole_look;
    let mut kind = CellKind::Solid;
    for turn in 1..=51 {
        let report = state
            .step(
                &Rules::default(),
                &content,
                Frame {
                    requests: if turn == 1 { &start } else { &[] },
                    moving: types::Set::default(),
                    run: Run::Runs,
                    view: View(Pair { x: 0, y: 0 }),
                    others: &others,
                },
            )
            .unwrap();
        if let Some(show) = shows.iter().find(|show| show.turn == turn) {
            look = show.look;
            kind = CellKind::Air;
            one_cell_draw(&report, look);
        } else if turn == 50 {
            kind = stock.kind;
            look = whole_look;
            one_cell_draw(&report, look);
        } else {
            assert_eq!(report.written.len(), 0, "{turn}");
            assert_eq!(report.drawn.len(), 0, "{turn}");
        }
        let loaded_cell = state.cells.get(AT).unwrap();
        assert_eq!(loaded_cell.kind, kind, "cell at turn {turn}");
        assert_eq!(loaded_cell.look, look, "cell at turn {turn}");
        assert_eq!(loaded_cell.mark, stock.mark, "cell at turn {turn}");
        assert!(matches!(loaded_cell.mark, Mark::Reacting(_)));
        let place = &state.places.0[tilemap::PLACE_COUNT - 1];
        assert_place(place, turn, &shows);
        if turn == 4 {
            assert_eq!(
                report.sounds,
                [sound::EffectOffer::usual(sound::CueId::BlockCrumbles)]
            );
        } else {
            assert_eq!(report.sounds.len(), 0, "{turn}");
        }
    }
}

fn assert_place(place: &Place, turn: usize, shows: &[NativeShow]) {
    if turn == 51 {
        assert_eq!(place, &Place::Free);
    } else {
        assert_running(place, turn, shows);
    }
}

fn assert_running(place: &Place, turn: usize, shows: &[NativeShow]) {
    let Place::Running(running) = place else {
        panic!("no running place at turn {turn}");
    };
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
