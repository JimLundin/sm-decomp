from ordered import FrozenOrderedDict

from sm_tools.ci.core.volume import counted, crates, report

TREE = """app v0.1.0 (/repo/crates/app)
game v0.1.0 (/repo/crates/game)
types v0.1.0 (/repo/crates/clean/types)
game v0.1.0 (/repo/crates/game) (*)
serde v1.0.229
"""
FILES = (
    ("crates/game/src/lib.rs", 10),
    ("crates/game/src/production.rs", 25),
    ("crates/clean/types/src/lib.rs", 7),
    ("crates/gamepad/src/lib.rs", 9),
)


def test_the_crates_are_the_workspace_paths_cargo_tree_lists_once() -> None:
    assert crates(TREE, "/repo") == (
        "crates/app",
        "crates/clean/types",
        "crates/game",
    )


def test_each_crate_sums_its_own_src_files_only() -> None:
    lines = counted(FILES, ("crates/app", "crates/clean/types", "crates/game"))
    assert lines == FrozenOrderedDict({
        "crates/app": 0,
        "crates/clean/types": 7,
        "crates/game": 35,
    })


def test_the_report_sums_the_binary_and_names_the_change() -> None:
    now = FrozenOrderedDict({"crates/clean/types": 7, "crates/game": 35})
    was = FrozenOrderedDict({"crates/clean/types": 5, "crates/game": 40})
    text = report(
        now, FrozenOrderedDict({"crates/verify": 3}), ("e439baad5", was, {})
    )
    lines = text.splitlines()
    assert "engine total 42 of 60000 (59958 under), -3 since e439baad5" in lines
    assert any(
        line.startswith("crates/game") and line.endswith("-5") for line in lines
    )
    assert any(line.startswith("crates/clean (1 crates)") for line in lines)
    assert any(
        line.startswith("crates/verify") and line.endswith("+3")
        for line in lines
    )


def test_over_the_ceiling_says_by_how_much() -> None:
    text = report(
        FrozenOrderedDict({"crates/game": 61_000}), FrozenOrderedDict(), None
    )
    assert "engine total 61000 of 60000 (+1000 over)" in text.splitlines()
