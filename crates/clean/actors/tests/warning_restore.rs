use actors::warning::picture::{PositionedGlyph, WarningArtUpdate, WarningContent, WarningSheet};
use actors::warning::state::{
    HeadingHold, WARNING_GLOW_LOOKS, WarningArtProgress, WarningPhase, WarningTypingProgress,
};
use actors::warning::text::{
    WarningEnglishCell, WarningEnglishProgram, WarningSubtitle, WarningTerminalRest,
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
const GLOW: [[Colour; 3]; WARNING_GLOW_LOOKS] = [[Colour::new(0).unwrap(); 3]; WARNING_GLOW_LOOKS];

fn english() -> WarningEnglishProgram {
    WarningEnglishProgram {
        cells: Program(Vec::from([
            clip::show(
                WarningEnglishCell::Letter {
                    glyph: LETTER,
                    stroke: None,
                },
                Frames::of::<3>(),
            ),
            Step::End,
        ])),
        terminal_rest: TERMINAL_REST,
    }
}

const fn content<'a>(
    english: &'a WarningEnglishProgram,
    subtitle: Option<&'a WarningSubtitle>,
) -> WarningContent<'a, u8> {
    WarningContent {
        schedule: &[OPENING_ART, FINAL_ART],
        heading: &[LETTER],
        subtitle,
        english,
        glow_palettes: &GLOW,
    }
}

#[test]
fn accepts_saved_art_and_english_progress_within_the_current_content() {
    let english = english();
    let content = content(&english, None);
    let running = |cursor| WarningPhase::Typing(WarningTypingProgress::Running(cursor));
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
    let invalid = [
        WarningPhase::SettingArt(WarningArtProgress::new(2, 3).unwrap()),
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
    ];
    for phase in valid {
        assert!(content.accepts_phase(phase), "{phase:?}");
    }
    for phase in invalid {
        assert!(!content.accepts_phase(phase), "{phase:?}");
    }
}

#[test]
fn accepts_an_armed_subtitle_only_at_its_start_with_an_admitted_delay() {
    let english = english();
    let subtitle = WarningSubtitle::new(Frames::of::<3>(), Vec::from([LETTER]));
    let with_subtitle = content(&english, Some(&subtitle));
    let wait = |text| WarningPhase::SubtitleWait {
        subtitle: text,
        english: clip::START,
    };
    let armed = subtitle.start();
    assert!(with_subtitle.accepts_phase(wait(armed)));
    assert!(with_subtitle.accepts_phase(wait(Cursor {
        hold: Frames::ONE,
        ..armed
    })));
    assert!(!content(&english, None).accepts_phase(wait(armed)));
    for cursor in [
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
    ] {
        assert!(!with_subtitle.accepts_phase(wait(cursor)), "{cursor:?}");
    }
    assert!(!with_subtitle.accepts_phase(WarningPhase::SubtitleWait {
        subtitle: armed,
        english: Cursor {
            hold: Frames::of::<2>(),
            ..clip::START
        },
    }));
}

#[test]
fn accepts_saved_early_end_rest_only_with_a_subtitle_and_within_the_terminal_rest() {
    let english = english();
    let subtitle = WarningSubtitle::new(Frames::of::<5>(), Vec::from([LETTER]));
    let with_subtitle = content(&english, Some(&subtitle));
    let without_subtitle = content(&english, None);
    let rest = |left| {
        WarningPhase::Typing(WarningTypingProgress::EarlyEnd(
            WarningTerminalRest::new(left).unwrap(),
        ))
    };
    for left in 0..=TERMINAL_REST.get() {
        assert!(with_subtitle.accepts_phase(rest(left)));
        assert!(!without_subtitle.accepts_phase(rest(left)));
    }
    assert!(!with_subtitle.accepts_phase(rest(3)));
}

#[test]
fn english_admission_accepts_altered_lettering_and_timing() {
    assert!(english().is_admissible());
    let authored = WarningEnglishProgram {
        cells: Program(Vec::from([
            clip::show(WarningEnglishCell::Blank(Pair { x: 0, y: 0 }), Frames::ONE),
            clip::show(
                WarningEnglishCell::Letter {
                    glyph: PositionedGlyph {
                        cell: Pair { x: 31, y: 31 },
                        ..LETTER
                    },
                    stroke: None,
                },
                Frames::of::<65_535>(),
            ),
            Step::End,
        ])),
        terminal_rest: WarningTerminalRest::new(0).unwrap(),
    };
    assert!(authored.is_admissible());
}

#[test]
fn english_admission_requires_shows_followed_by_one_end() {
    let show = || clip::show(WarningEnglishCell::Blank(LETTER.cell), Frames::ONE);
    for steps in [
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
    ] {
        let program = WarningEnglishProgram {
            cells: Program(steps),
            terminal_rest: TERMINAL_REST,
        };
        assert!(!program.is_admissible(), "{program:?}");
    }
}

#[test]
fn english_admission_checks_the_plane_position_for_letters_and_blanks() {
    for cell in [Pair { x: 32, y: 31 }, Pair { x: 31, y: 32 }] {
        for show in [
            WarningEnglishCell::Blank(cell),
            WarningEnglishCell::Letter {
                glyph: PositionedGlyph { cell, ..LETTER },
                stroke: None,
            },
        ] {
            let program = WarningEnglishProgram {
                cells: Program(Vec::from([clip::show(show, Frames::ONE), Step::End])),
                terminal_rest: TERMINAL_REST,
            };
            assert!(!program.is_admissible(), "{program:?}");
        }
    }
}

#[test]
fn warning_content_serialization_includes_program_timing() {
    let english = english();
    let changed = WarningEnglishProgram {
        cells: english.cells.clone(),
        terminal_rest: WarningTerminalRest::new(0).unwrap(),
    };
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
