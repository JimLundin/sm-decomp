lazy from pathlib import Path

import pytest
from ordered import FrozenOrderedDict

from sm_tools.ci.core.volume import (
    change,
    counted,
    crates,
    no_app,
    pinned,
    report,
    wrong_scc,
)
from sm_tools.ci.shell.volume import counts
from sm_tools.shell.process import run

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
    text = report(now, ("e439baad5", was))
    lines = text.splitlines()
    assert "engine total 42 of 60000 (59958 under), -3 since e439baad5" in lines
    assert any(
        line.startswith("crates/game") and line.endswith("-5") for line in lines
    )
    assert any(line.startswith("crates/clean (1 crates)") for line in lines)


def test_the_change_is_read_back_from_the_report() -> None:
    now = FrozenOrderedDict({"crates/game": 35})
    assert (
        change(
            report(now, ("e439baad5", FrozenOrderedDict({"crates/game": 30})))
        )
        == 5
    )
    assert (
        change(
            report(now, ("e439baad5", FrozenOrderedDict({"crates/game": 40})))
        )
        == -5
    )
    assert change(report(now, None)) is None


def test_over_the_ceiling_says_by_how_much() -> None:
    text = report(FrozenOrderedDict({"crates/game": 61_000}), None)
    assert "engine total 61000 of 60000 (+1000 over)" in text.splitlines()


def workspace(root: Path) -> None:
    files = {
        "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\nresolver = "2"',
        "crates/app/Cargo.toml": (
            '[package]\nname = "app"\nedition = "2021"\n'
            '[dependencies]\ngame = { path = "../game" }'
        ),
        "crates/app/src/main.rs": "fn main() {}",
        "crates/game/Cargo.toml": '[package]\nname = "game"\nedition = "2021"',
        "crates/game/src/lib.rs": "",
    }
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)
    try:
        locked = run(("cargo", "generate-lockfile", "--offline"), cwd=root)
    except FileNotFoundError:
        pytest.skip("cargo is not installed")
    assert locked.status == 0, locked.output()


def test_a_checkout_reached_through_a_symlink_finds_its_crates(
    tmp_path: Path,
) -> None:
    real = tmp_path / "real"
    workspace(real)
    link = tmp_path / "link"
    link.symlink_to(real, target_is_directory=True)
    assert tuple(counts(link, "true")) == ("crates/app", "crates/game")


def test_a_set_without_the_app_refuses() -> None:
    assert no_app(("crates/app", "crates/game"), "/repo") is None
    assert no_app((), "/repo") is not None
    assert no_app(crates(TREE, "/elsewhere"), "/elsewhere") is not None


def test_only_the_pinned_scc_runs() -> None:
    pin = pinned("UV=0.13.8\nSCC=4.1.0\nRUFF=0.17.6\n")
    assert pin == "4.1.0"
    assert wrong_scc("scc version 4.1.0\n", pin) is None
    assert wrong_scc("scc version 3.5.0\n", pin) is not None
    assert wrong_scc("", pin) is not None
    assert wrong_scc("scc version 4.1.0\n", pinned("UV=0.13.8\n")) is not None
