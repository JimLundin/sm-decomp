#![cfg(test)]

use actors::warning::picture::{PositionedGlyph, WarningArtUpdate, WarningContent, WarningSheet};
use actors::warning::state::{
    HeadingHold, WARNING_GLOW_LOOKS, WarningArtProgress, WarningPhase, WarningTypingProgress,
};
use actors::warning::text::{
    WarningEnglishCell, WarningEnglishProgram, WarningStroke, WarningSubtitle, WarningTerminalRest,
};
use render::Colour;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times, clip};
use types::{Look, Pair, Picture};

const LETTER: PositionedGlyph = PositionedGlyph {
    cell: Pair { x: 2, y: 1 },
    glyph: Look::unflipped(Picture::new(1).unwrap()),
};
const OPENING_ART: &[WarningArtUpdate<u8>] = &[
    WarningArtUpdate {
        sheet: WarningSheet::Sprites,
        first_tile: 0,
        tiles: &[1],
    },
    WarningArtUpdate {
        sheet: WarningSheet::Foreground,
        first_tile: 1,
        tiles: &[1],
    },
];
const FINAL_ART: &[WarningArtUpdate<u8>] = &[WarningArtUpdate {
    sheet: WarningSheet::Foreground,
    first_tile: 2,
    tiles: &[2],
}];
const TERMINAL_REST: WarningTerminalRest = WarningTerminalRest::new(2).unwrap();
const BLACK: Colour = Colour::new(0).unwrap();
const BLACK_LOOK: [Colour; 3] = [BLACK; 3];
const GLOW: [[Colour; 3]; WARNING_GLOW_LOOKS] = [BLACK_LOOK; WARNING_GLOW_LOOKS];

fn english() -> WarningEnglishProgram {
    WarningEnglishProgram::new(
        Program(Vec::from([
            clip::show(
                WarningEnglishCell::Letter {
                    glyph: LETTER,
                    stroke: WarningStroke::Silent,
                },
                Frames::of::<3>(),
            ),
            Step::End,
        ])),
        TERMINAL_REST,
    )
    .unwrap()
}

fn glow() -> render::colour_effects::ColourEffect<render::ColourBand> {
    actors::warning::picture::heading_glow(render::ActorOwner(7), &GLOW)
        .expect("valid heading glow")
}

const fn content<'a>(
    english: &'a WarningEnglishProgram,
    glow: &'a render::colour_effects::ColourEffect<render::ColourBand>,
) -> WarningContent<'a, u8> {
    WarningContent {
        schedule: &[OPENING_ART, FINAL_ART],
        heading: &[LETTER],
        subtitle: None,
        english,
        glow,
    }
}

fn accepted(content: &WarningContent<'_, u8>, phases: &[WarningPhase]) -> Vec<WarningPhase> {
    phases
        .iter()
        .copied()
        .filter(|&phase| content.can_accept_phase(phase))
        .collect()
}

fn refused(content: &WarningContent<'_, u8>, phases: &[WarningPhase]) -> Vec<WarningPhase> {
    phases
        .iter()
        .copied()
        .filter(|&phase| !content.can_accept_phase(phase))
        .collect()
}

type Cells = Program<clip::Clip<WarningEnglishCell>>;

#[derive(serde::Serialize)]
struct SavedEnglish<'a> {
    cells: &'a Cells,
    terminal_rest: u16,
}

fn saved(cells: &Cells, terminal_rest: u16) -> String {
    toml::to_string(&SavedEnglish {
        cells,
        terminal_rest,
    })
    .unwrap()
}

fn check_refusal(cells: &Cells) -> Option<WarningEnglishProgram> {
    let result = WarningEnglishProgram::new(cells.clone(), TERMINAL_REST);
    assert_eq!(
        result,
        Err(actors::refusal::ActorContentError::WarningEnglish)
    );
    assert_eq!(
        toml::from_str::<WarningEnglishProgram>(&saved(cells, TERMINAL_REST.get())).ok(),
        None
    );
    result.ok()
}

fn admitted(programs: &[Cells]) -> Vec<WarningEnglishProgram> {
    programs.iter().filter_map(check_refusal).collect()
}

fn round_trip(program: &WarningEnglishProgram) -> WarningEnglishProgram {
    let input = saved(program.cells(), program.terminal_rest().get());
    assert_eq!(toml::to_string(program).unwrap(), input);
    toml::from_str(&input).unwrap()
}

#[test]
fn english_saved_plane_edges_and_rest_limits() {
    for show in [Pair { x: 0, y: 0 }, Pair { x: 31, y: 31 }]
        .into_iter()
        .flat_map(plane_shows)
    {
        let cells = Program(Vec::from([clip::show(show, Frames::ONE), Step::End]));
        for rest in [0, 65_534] {
            let program =
                WarningEnglishProgram::new(cells.clone(), WarningTerminalRest::new(rest).unwrap())
                    .unwrap();
            let loaded = round_trip(&program);
            assert_eq!(loaded.cells(), &cells);
            assert_eq!(loaded.terminal_rest().get(), rest);
        }
        assert_eq!(
            toml::from_str::<WarningEnglishProgram>(&saved(&cells, 65_535)).ok(),
            None
        );
    }
}

const fn running(cursor: Cursor) -> WarningPhase {
    WarningPhase::Typing(WarningTypingProgress::Running(cursor))
}

const fn refused_typing(art: WarningPhase, cell: Cursor) -> [WarningPhase; 7] {
    [
        art,
        running(Cursor {
            at: At::Before(StepIndex(1)),
            ..clip::START
        }),
        running(Cursor {
            hold: Frames::of::<2>(),
            ..clip::START
        }),
        running(Cursor {
            at: At::On(StepIndex(1)),
            ..cell
        }),
        running(Cursor {
            at: At::On(StepIndex(2)),
            ..cell
        }),
        running(Cursor {
            hold: Frames::of::<4>(),
            ..cell
        }),
        running(Cursor {
            counter: Times::new(1),
            ..cell
        }),
    ]
}

#[test]
fn accepts_saved_art_and_english_progress_within_the_current_content() {
    let english = english();
    let effect = glow();
    let content = content(&english, &effect);
    let cell = Cursor {
        at: At::On(StepIndex(0)),
        hold: Frames::of::<3>(),
        counter: None,
    };
    let valid = [
        WarningPhase::WarningReady,
        WarningPhase::SettingArt(WarningArtProgress::new(1, 2).unwrap()),
        WarningPhase::Heading(HeadingHold::FULL),
        running(clip::START),
        running(cell),
        running(Cursor {
            hold: Frames::ONE,
            ..cell
        }),
        WarningPhase::EscapeReady,
        WarningPhase::Escape,
    ];
    let invalid = refused_typing(
        WarningPhase::SettingArt(WarningArtProgress::new(2, 3).unwrap()),
        cell,
    );
    assert_eq!(accepted(&content, &valid), valid);
    assert_eq!(refused(&content, &invalid), invalid);
}

const fn armed_wait(text: Cursor) -> WarningPhase {
    WarningPhase::SubtitleWait {
        subtitle: text,
        english: clip::START,
    }
}

fn stale_subtitle_waits(armed: Cursor) -> [WarningPhase; 4] {
    [
        Cursor {
            hold: Frames::of::<4>(),
            ..armed
        },
        Cursor {
            at: At::Before(StepIndex(1)),
            ..armed
        },
        Cursor {
            at: At::On(StepIndex(0)),
            hold: Frames::ONE,
            ..armed
        },
        Cursor {
            counter: Times::new(1),
            ..armed
        },
    ]
    .map(armed_wait)
}

#[test]
fn accepts_an_armed_subtitle_only_at_its_start_with_an_admitted_delay() {
    let english = english();
    let effect = glow();
    let subtitle = WarningSubtitle::new(Frames::of::<3>(), Vec::from([LETTER]));
    let with_subtitle = WarningContent {
        subtitle: Some(&subtitle),
        ..content(&english, &effect)
    };
    let armed = subtitle.start();
    let armed_waits = [
        armed_wait(armed),
        armed_wait(Cursor {
            hold: Frames::ONE,
            ..armed
        }),
    ];
    assert_eq!(accepted(&with_subtitle, &armed_waits), armed_waits);
    assert_eq!(
        refused(&content(&english, &effect), &[armed_wait(armed)]),
        [armed_wait(armed)]
    );
    let stale_waits = stale_subtitle_waits(armed);
    assert_eq!(refused(&with_subtitle, &stale_waits), stale_waits);
    let held_english = [WarningPhase::SubtitleWait {
        subtitle: armed,
        english: Cursor {
            hold: Frames::of::<2>(),
            ..clip::START
        },
    }];
    assert_eq!(refused(&with_subtitle, &held_english), held_english);
}

#[test]
fn accepts_saved_early_end_rest_only_with_a_subtitle_and_within_the_terminal_rest() {
    let english = english();
    let effect = glow();
    let subtitle = WarningSubtitle::new(Frames::of::<5>(), Vec::from([LETTER]));
    let with_subtitle = WarningContent {
        subtitle: Some(&subtitle),
        ..content(&english, &effect)
    };
    let without_subtitle = content(&english, &effect);
    let rest = |left| {
        WarningPhase::Typing(WarningTypingProgress::EarlyEnd(
            WarningTerminalRest::new(left).unwrap(),
        ))
    };
    let rests: Vec<WarningPhase> = (0..=TERMINAL_REST.get()).map(rest).collect();
    assert_eq!(accepted(&with_subtitle, &rests), rests);
    assert_eq!(refused(&without_subtitle, &rests), rests);
    assert_eq!(refused(&with_subtitle, &[rest(3)]), [rest(3)]);
}

#[test]
fn english_admission_accepts_altered_lettering_and_timing() {
    let authored = WarningEnglishProgram::new(
        Program(Vec::from([
            clip::show(WarningEnglishCell::Blank(Pair { x: 0, y: 0 }), Frames::ONE),
            clip::show(
                WarningEnglishCell::Letter {
                    glyph: PositionedGlyph {
                        cell: Pair { x: 31, y: 31 },
                        ..LETTER
                    },
                    stroke: WarningStroke::Silent,
                },
                Frames::of::<65_535>(),
            ),
            Step::End,
        ])),
        WarningTerminalRest::new(0).unwrap(),
    )
    .unwrap();
    let programs = [english(), authored];
    assert_eq!(programs.each_ref().map(round_trip), programs);
}

#[test]
fn english_admission_requires_shows_followed_by_one_end() {
    let show = || clip::show(WarningEnglishCell::Blank(LETTER.cell), Frames::ONE);
    let programs = [
        Vec::new(),
        Vec::from([Step::End]),
        Vec::from([show()]),
        Vec::from([show(), Step::End, show()]),
        Vec::from([show(), Step::End, Step::End]),
        Vec::from([show(), Step::Goto(StepIndex(0)), Step::End]),
        Vec::from([
            show(),
            Step::Repeat {
                from: StepIndex(0),
                times: Times::new(2).unwrap(),
            },
            Step::End,
        ]),
    ]
    .map(Program);
    assert_eq!(admitted(&programs), []);
}

const fn plane_shows(cell: Pair<u16>) -> [WarningEnglishCell; 2] {
    [
        WarningEnglishCell::Blank(cell),
        WarningEnglishCell::Letter {
            glyph: PositionedGlyph { cell, ..LETTER },
            stroke: WarningStroke::Silent,
        },
    ]
}

#[test]
fn english_admission_checks_the_plane_position_for_letters_and_blanks() {
    let programs: Vec<Cells> = [Pair { x: 32, y: 31 }, Pair { x: 31, y: 32 }]
        .into_iter()
        .flat_map(plane_shows)
        .map(|show| Program(Vec::from([clip::show(show, Frames::ONE), Step::End])))
        .collect();
    assert_eq!(admitted(&programs), []);
}

#[test]
fn warning_content_serialization_includes_program_timing() {
    let english = english();
    let changed = WarningEnglishProgram::new(
        english.cells().clone(),
        WarningTerminalRest::new(0).unwrap(),
    )
    .unwrap();
    assert_ne!(
        toml::to_string(&english).unwrap(),
        toml::to_string(&changed).unwrap()
    );

    let subtitle = WarningSubtitle::new(Frames::of::<3>(), Vec::from([LETTER]));
    let changed_subtitle = WarningSubtitle::new(Frames::ONE, Vec::from([LETTER]));
    assert_ne!(
        toml::to_string(&subtitle).unwrap(),
        toml::to_string(&changed_subtitle).unwrap()
    );
}

#[test]
fn reading_a_subtitle_requires_one_single_run_show() {
    #[derive(serde::Serialize)]
    struct SubtitleRows {
        delay: Frames,
        rows: Program<clip::Clip<Vec<PositionedGlyph>>>,
    }

    let delay = Frames::of::<3>();
    for cells in [Vec::from([LETTER]), Vec::new()] {
        let subtitle = WarningSubtitle::new(delay, cells);
        let stored = toml::to_string(&subtitle).unwrap();
        assert_eq!(
            toml::from_str::<WarningSubtitle>(&stored).unwrap(),
            subtitle
        );
    }
    for rows in [
        Vec::new(),
        Vec::from([clip::show(Vec::from([LETTER]), Frames::of::<2>())]),
        Vec::from([clip::show(Vec::from([LETTER]), Frames::ONE), Step::End]),
    ] {
        let saved = toml::to_string(&SubtitleRows {
            delay,
            rows: Program(rows),
        })
        .unwrap();
        let error = toml::from_str::<WarningSubtitle>(&saved).unwrap_err();
        assert_ne!(
            error.message().find("invalid warning subtitle program"),
            None,
            "{error}"
        );
    }
}

#[test]
fn heading_restores_only_on_an_existing_single_turn_look() {
    use actors::warning::state::WarningState;
    let english = english();
    let effect = glow();
    let content = content(&english, &effect);
    let accepted = |cursor| {
        Some(cursor).filter(|&glow| {
            content.can_accept(WarningState {
                phase: WarningPhase::Heading(HeadingHold::FULL),
                glow,
            })
        })
    };
    let last = Cursor {
        at: At::On(StepIndex(15)),
        ..clip::START
    };
    assert_eq!(accepted(last), Some(last));
    assert_eq!(effect.advance(last), Some(WarningState::ready().glow));
    for stale in [
        clip::START,
        Cursor {
            at: At::On(StepIndex(16)),
            ..last
        },
        Cursor {
            hold: Frames::of::<2>(),
            ..last
        },
        Cursor {
            counter: Times::new(1),
            ..last
        },
    ] {
        assert_eq!(accepted(stale), None);
    }
}
