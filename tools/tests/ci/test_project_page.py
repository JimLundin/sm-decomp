from pathlib import PurePosixPath

from standards_rust.rules.cargo import Package
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.codebase import changes, code_map, stretch_rows
from sm_tools.core.repository.data import Stretch
from sm_tools.core.repository.files import Counts, tagged


def row(**fields: str | int | bool) -> FrozenOrderedDict[str, str | int | bool]:
    return FrozenOrderedDict.of(fields)


def test_each_stretch_holds_the_frames_up_to_the_reach() -> None:
    stretches = FrozenList((
        Stretch(name="Boot", frames=(1, 100), issue=1),
        Stretch(name="Title", frames=(101, 300), issue=2),
        Stretch(name="Ceres", frames=(301, 400), issue=3),
    ))
    assert stretch_rows(stretches, reach=101) == (
        row(name="Boot", first=1, last=100, held=100, issue=1),
        row(name="Title", first=101, last=300, held=1, issue=2),
        row(name="Ceres", first=301, last=400, held=0, issue=3),
    )
    held = FrozenList(
        row.get("held")
        for reach in (300, 0)
        for row in stretch_rows(stretches, reach=reach)
    )
    assert held == (100, 200, 0, 0, 0, 0)


def test_changes_count_the_commits_that_name_each_file() -> None:
    log = "b.rs\na.rs\n\nb.rs\n\n\nb.rs\n"
    assert changes(log) == FrozenOrderedDict.of({"a.rs": 1, "b.rs": 3})
    assert not changes("")


def test_the_code_map_holds_measured_rust_files_of_the_crates() -> None:
    counts = Counts(lines=12, code=9, comments=2, blanks=1)
    measurements = FrozenOrderedDict.of({
        "crates/game/src/lib.rs": ("Rust", counts),
        "crates/game/src/tests.rs": ("Rust", counts),
        "crates/game/Cargo.toml": ("TOML", counts),
        "tools/build.rs": ("Rust", counts),
    })
    names = FrozenList((*measurements, "crates/game/src/unmeasured.rs"))
    game = Package(name="game", path=PurePosixPath("crates/game"))
    found = tagged(
        names,
        measurements=measurements,
        packages=FrozenList((game,)),
        test_targets=FrozenList(),
    )
    files = FrozenOrderedDict(found)
    changed = FrozenOrderedDict.of({"crates/game/src/lib.rs": 4})
    assert code_map(files, changed=changed) == (
        row(path="crates/game/src/lib.rs", lines=9, tests=False, changes=4),
        row(path="crates/game/src/tests.rs", lines=9, tests=True, changes=0),
    )
