use super::{
    Becomes, COLUMN, DRAW_END, Direction, ENTRIES, Family, Flip, Frames, ImportedScript, Look,
    Lorom, Mark, OwnStep, PLM_BANK, Pair, PatternCell, PatternLine, Picture, ReactionId, ReactsTo,
    Reader, Refused, Runs, Script, StandInWay, Step, Why, first_wait, load_with_places, op, script,
    whole_look,
};
use crate::rom::{RomAddress, TestPatch, blank_image};
use data::assets::audio::{CueId, EffectOffer};
use data::level::{BlockKind, BombableBts, PlmChoice};
use data::room::Area;

fn put(offset: u16, values: &[u16]) -> TestPatch {
    TestPatch::words(RomAddress::new(PLM_BANK, offset), values)
}

fn invented_with(changes: Vec<TestPatch>) -> Vec<u8> {
    let patches: Vec<TestPatch> = [
        put(0x9000, &[op::GO_TO, 0x9100]),
        put(0x9100, &[3, 0x9200, op::REGROW[0], op::END]),
        put(
            0x9200,
            &[
                0x0002, 0x0412, 0xb013, 0xff00, 0x8002, 0xd014, 0xcc15, DRAW_END,
            ],
        ),
    ]
    .into_iter()
    .chain(changes)
    .collect();
    blank_image(0x30_0000, &patches)
}

fn invented() -> Vec<u8> {
    invented_with(Vec::new())
}

fn invented_pattern() -> Vec<PatternLine> {
    let picture = |index| Picture::new(index).unwrap();
    Vec::from([
        PatternLine {
            offset: Pair { x: 0, y: 0 },
            direction: Direction::Across,
            cells: Vec::from([
                PatternCell {
                    becomes: Becomes::Air,
                    look: Look {
                        picture: picture(0x12),
                        flip: Flip::Across,
                    },
                },
                PatternCell {
                    becomes: Becomes::Block(ReactsTo::Touches),
                    look: Look::unflipped(picture(0x13)),
                },
            ]),
        },
        PatternLine {
            offset: Pair { x: 0, y: -1 },
            direction: Direction::Down,
            cells: Vec::from([
                PatternCell {
                    becomes: Becomes::StandIn(StandInWay::Down),
                    look: Look::unflipped(picture(0x14)),
                },
                PatternCell {
                    becomes: Becomes::Block(ReactsTo::Shots),
                    look: Look {
                        picture: picture(0x15),
                        flip: Flip::Both,
                    },
                },
            ]),
        },
    ])
}

#[test]
fn a_list_reads_as_its_steps_its_go_to_followed() {
    let image = invented();
    let ImportedScript { program, positions } =
        script(Reader::new(Lorom::new(&image), "test block script"), 0x9000).unwrap();
    let pattern = invented_pattern();
    assert_eq!(
        program.steps(),
        [
            Step::Show {
                shows: pattern,
                hold: Frames::new(3).unwrap()
            },
            Step::Family(OwnStep::Regrow),
            Step::End,
        ]
    );
    assert_eq!(
        positions,
        [
            Vec::from([0x9000, 0x9100]),
            Vec::from([0x9104]),
            Vec::from([0x9106])
        ]
    );
}

#[test]
fn a_show_of_no_frames_and_a_list_that_loops_are_refused() {
    let empty = invented_with(Vec::from([put(0x9100, &[0, 0x9200])]));
    assert_eq!(
        script(Reader::new(Lorom::new(&empty), "test block script"), 0x9100),
        Err(Refused::new("test block script", Why::Range))
    );
    let looping = invented_with(Vec::from([
        put(0x9100, &[0, 0x9200]),
        put(0x9100, &[op::GO_TO, 0x9000]),
    ]));
    assert_eq!(
        script(
            Reader::new(Lorom::new(&looping), "test block script"),
            0x9000
        ),
        Err(Refused::new("test block script", Why::Layout))
    );
}

#[test]
fn imported_first_wait_uses_the_same_range_as_a_show() {
    let address = 0x9300;
    for (wait, expected) in [
        (0, Err(Refused::new("test first wait", Why::Range))),
        (1, Ok(Frames::ONE)),
        (32767, Ok(Frames::new(32767).unwrap())),
        (32768, Err(Refused::new("test first wait", Why::Range))),
    ] {
        let image = invented_with(Vec::from([put(address, &[wait])]));
        let read = Reader::new(Lorom::new(&image), "test first wait");
        assert_eq!(first_wait(read, Some(address)), expected);
        assert_eq!(first_wait(read, None), Ok(Frames::ONE));
    }
}

#[test]
fn an_empty_pattern_line_is_refused() {
    let image = invented_with(Vec::from([put(0x9200, &[COLUMN, DRAW_END])]));
    let read = Reader::new(Lorom::new(&image), "test block script");
    assert_eq!(
        script(read, 0x9000),
        Err(Refused::new("test block script", Why::Layout))
    );
}

fn check_script_places(places: &super::Places, id: ReactionId, reaction: &data::blocks::Reaction) {
    for script in [Script::Broken, Script::Touched, Script::Revealed] {
        for step in 0..reaction.rows.scripts[script].steps().len() {
            let position = places.position_of(id, script, step).unwrap();
            assert_eq!(places.step_at(id, script, position), Some(step));
        }
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_games_reactions_import_with_their_marks() {
    let rom = crate::rom::required_rom();
    let super::PlacedReactions { reactions, places } = load_with_places(rom.lorom()).unwrap();
    assert_eq!(reactions.all().len(), ENTRIES.len());
    for (index, reaction) in reactions.all().iter().enumerate() {
        let id = ReactionId(u16::try_from(index).unwrap());
        assert_eq!(reactions.named(&reaction.name), Some(id));
        assert!(
            reaction.rows.scripts[Script::Broken]
                .steps()
                .last()
                .eq(&Some(&Step::End)),
            "{} does not end its broken script",
            reaction.name
        );
        let touched = reaction.rows.family == Family::Bomb;
        assert_eq!(
            !reaction.rows.scripts[Script::Touched].steps().is_empty(),
            touched,
            "{}",
            reaction.name
        );
        check_script_places(&places, id, reaction);
        let plm = places.plm_of(id, Script::Broken).unwrap();
        assert_eq!(places.runs(plm), Some(Runs::Script(id, Script::Broken)));
    }
    check_crumbling_marks(&reactions);
}

fn check_crumbling_marks(reactions: &super::Reactions) {
    let crumble = reactions.named("crumble-1x1-regrows").unwrap();
    assert_eq!(reactions.get(crumble).unwrap().rows.first_wait.get(), 4);
    assert!(
        reactions.get(crumble).unwrap().rows.scripts[Script::Broken]
            .steps()
            .first()
            .eq(&Some(&Step::Signal(EffectOffer::usual(
                CueId::BlockCrumbles
            )))),
        "the crumbling block does not start with its sound"
    );
    assert_eq!(
        reactions.mark(BlockKind::Special(PlmChoice::Common(0)), Area::Crateria),
        Ok(Some(Mark::Reaction(crumble)))
    );
    assert_eq!(
        reactions.mark(BlockKind::Bombable(BombableBts::Inert(0)), Area::Crateria),
        Ok(Some(Mark::Inert))
    );
    assert_eq!(
        reactions.mark(BlockKind::Special(PlmChoice::Common(0x46)), Area::Crateria),
        Ok(Some(Mark::Scroll))
    );
}

#[test]
fn a_flipped_whole_look_is_refused() {
    assert_eq!(whole_look(0x8058), Picture::new(0x58));
    assert_eq!(whole_look(0x8458), None);
    assert_eq!(whole_look(0x8858), None);
}
