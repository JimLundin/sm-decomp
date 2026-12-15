from pathlib import PurePosixPath
from typing import Final

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.copies import TAIL, Source, findings, normal, origins
from sm_tools.lane.core.prereview import Added

SCREEN: Final = "const FACING_THE_SCREEN: PoseId = PoseId(0);"
BLOCKS: Final = "let blocks = door.blocks.iter().filter(|b| b.open);"
DOORS: Final = "let doors = room.doors.iter().filter(|d| d.shut);"
STEP: Final = "if let Some(step) = step.and_then(Step::next) {"


def test_plain_lines_are_skipped_and_whitespace_does_not_matter() -> None:
    assert (
        normal("  let  pose =\tPoseId(0);   // facing the screen")
        == "let pose = PoseId(0); // facing the screen"
    )
    for plain in (
        "        }));",
        "Ok(())",
        "/// The pose Samus faces the screen in, from the original.",
        "pub(crate) use crate::replay::played::start::{State, Samus, Hud};",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
    ):
        assert normal(plain) is None, plain


def test_a_block_only_the_original_holds_is_named_outside_test_files() -> None:
    start = f"fn a() {{\n    {SCREEN}\n    let samus = Samus::fresh(FACING_THE_SCREEN);\n}}\n"
    known = origins(
        FrozenList((
            Source(
                path=PurePosixPath("crates/verify/src/start.rs"),
                text=start,
                commit=None,
            ),
            Source(
                path=PurePosixPath("crates/import/src/doors.rs"),
                text=f"{BLOCKS}\n{DOORS}\n{STEP}\n",
                commit="0123456789abcdef",
            ),
        )),
        forgotten=FrozenOrderedDict.of({
            "crates/game/src/shared.rs": f"fn shared() {{\n    {BLOCKS}\n}}\n",
            "crates/game/src/shared_tests.rs": SCREEN,
        }),
    )
    added = FrozenList((
        Added(
            path=PurePosixPath("crates/game/src/a.rs"), number=7, line=SCREEN
        ),
        Added(path=PurePosixPath("crates/game/src/a.rs"), number=8, line="}"),
        Added(
            path=PurePosixPath("crates/game/src/a.rs"),
            number=10,
            line="  let samus  = Samus::fresh(FACING_THE_SCREEN);",
        ),
        Added(
            path=PurePosixPath("crates/game/src/b.rs"), number=2, line=BLOCKS
        ),
        Added(path=PurePosixPath("crates/game/src/b.rs"), number=3, line=DOORS),
        Added(path=PurePosixPath("crates/game/src/c.rs"), number=1, line=DOORS),
        Added(path=PurePosixPath("crates/game/src/c.rs"), number=2, line=STEP),
        Added(
            path=PurePosixPath("crates/game/src/c/tests.rs"),
            number=1,
            line=DOORS,
        ),
        Added(
            path=PurePosixPath("crates/game/src/c/tests.rs"),
            number=2,
            line=STEP,
        ),
        Added(
            path=PurePosixPath("crates/game/src/c_tests.rs"),
            number=1,
            line=DOORS,
        ),
        Added(
            path=PurePosixPath("crates/game/src/c_tests.rs"),
            number=2,
            line=STEP,
        ),
    ))
    assert FrozenList(findings(added, known=known)) == (
        f"copy: crates/game/src/a.rs:7: this is verify's code (crates/verify/src/start.rs:2); {TAIL}",
        f"copy: crates/game/src/a.rs:10: this is verify's code (crates/verify/src/start.rs:3); {TAIL}",
        f"copy: crates/game/src/c.rs:1: this is import's code (crates/import/src/doors.rs:2 at 012345678); {TAIL}",
        f"copy: crates/game/src/c.rs:2: this is import's code (crates/import/src/doors.rs:3 at 012345678); {TAIL}",
    )
