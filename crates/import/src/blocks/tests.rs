use super::{
    Becomes, COLUMN, DRAW_END, Direction, ENTRIES, Family, Flip, Frames, ImportedScript, Look,
    Lorom, Mark, OwnStep, PLM_BANK, Pair, PatternCell, PatternLine, Picture, ReactionId, ReactsTo,
    Reader, Refused, Runs, Script, StandInWay, Step, Why, first_wait, load_with_places, op, script,
    whole_look,
};
use data::assets::audio::{CueId, EffectOffer};
use data::level::{BlockKind, BombableBts, PlmChoice};
use data::room::Area;

fn file(bank: u8, offset: u16) -> usize {
    (usize::from(bank & 0x7f) << 15) | usize::from(offset & 0x7fff)
}

fn put(image: &mut [u8], offset: u16, bytes: &[u8]) {
    crate::rom::write_test_bytes(image, file(PLM_BANK, offset), bytes);
}

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn invented() -> Vec<u8> {
    let mut image = vec![0; 0x30_0000];
    put(&mut image, 0x9000, &words(&[op::GO_TO, 0x9100]));
    put(
        &mut image,
        0x9100,
        &words(&[3, 0x9200, op::REGROW[0], op::END]),
    );
    put(
        &mut image,
        0x9200,
        &words(&[
            0x0002, 0x0412, 0xb013, 0xff00, 0x8002, 0xd014, 0xcc15, DRAW_END,
        ]),
    );
    image
}

#[test]
fn a_list_reads_as_its_steps_its_go_to_followed() {
    let image = invented();
    let ImportedScript { program, positions } =
        script(Reader::new(Lorom::new(&image), "test block script"), 0x9000).unwrap();
    let picture = |index| Picture::new(index).unwrap();
    let pattern = Vec::from([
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
    ]);
    assert_eq!(
        program.0,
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
    let mut image = invented();
    put(&mut image, 0x9100, &words(&[0, 0x9200]));
    assert_eq!(
        script(Reader::new(Lorom::new(&image), "test block script"), 0x9100),
        Err(Refused::new("test block script", Why::Range))
    );
    put(&mut image, 0x9100, &words(&[op::GO_TO, 0x9000]));
    assert_eq!(
        script(Reader::new(Lorom::new(&image), "test block script"), 0x9000),
        Err(Refused::new("test block script", Why::Layout))
    );
}

#[test]
fn imported_first_wait_uses_the_same_range_as_a_show() {
    let address = 0x9300;
    let mut image = invented();
    for (wait, expected) in [
        (0, Err(Refused::new("test first wait", Why::Range))),
        (1, Ok(Frames::ONE)),
        (32767, Ok(Frames::new(32767).unwrap())),
        (32768, Err(Refused::new("test first wait", Why::Range))),
    ] {
        put(&mut image, address, &words(&[wait]));
        let read = Reader::new(Lorom::new(&image), "test first wait");
        assert_eq!(first_wait(read, Some(address)), expected);
        assert_eq!(first_wait(read, None), Ok(Frames::ONE));
    }
}

#[test]
fn an_empty_pattern_line_is_refused() {
    let mut image = invented();
    put(&mut image, 0x9200, &words(&[COLUMN, DRAW_END]));
    let read = Reader::new(Lorom::new(&image), "test block script");
    assert_eq!(
        script(read, 0x9000),
        Err(Refused::new("test block script", Why::Layout))
    );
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
        assert_eq!(
            reaction.rows.scripts[Script::Broken].0.last(),
            Some(&Step::End)
        );
        let touched = reaction.rows.family == Family::Bomb;
        assert_eq!(
            !reaction.rows.scripts[Script::Touched].0.is_empty(),
            touched,
            "{}",
            reaction.name
        );
        let steps = [Script::Broken, Script::Touched, Script::Revealed]
            .into_iter()
            .flat_map(|script| {
                (0..reaction.rows.scripts[script].steps().len()).map(move |step| (script, step))
            });
        for (script, step) in steps {
            let position = places.position_of(id, script, step).unwrap();
            assert_eq!(places.step_at(id, script, position), Some(step));
        }
        let plm = places.plm_of(id, Script::Broken).unwrap();
        assert_eq!(places.runs(plm), Some(Runs::Script(id, Script::Broken)));
    }
    let crumble = reactions.named("crumble-1x1-regrows").unwrap();
    assert_eq!(reactions.get(crumble).unwrap().rows.first_wait.get(), 4);
    assert_eq!(
        reactions.get(crumble).unwrap().rows.scripts[Script::Broken]
            .0
            .first(),
        Some(&Step::Signal(EffectOffer::usual(CueId::BlockCrumbles)))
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
