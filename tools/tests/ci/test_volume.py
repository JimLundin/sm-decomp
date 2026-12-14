import json
from pathlib import PurePosixPath
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from standards_rust.rules.cargo import Package
from std.collections import FrozenOrderedDict

from sm_tools.ci.core.volume import change, counted, no_app, report
from sm_tools.ci.shell.volume import binary, counts
from sm_tools.repository.core.files import pinned, tagged, wrong_scc
from sm_tools.repository.shell import inventory
from sm_tools.repository.shell.cargo_graph import (
    IncompleteGraphError,
    read_graph,
)
from sm_tools.repository.shell.inventory import worktree_paths
from sm_tools.shell.git import git
from sm_tools.shell.process import CompletedProcess
lazy from sm_tools.repository.core.cargo_graph import Graph
lazy from sm_tools.repository.core.files import Counts


def graph(root: str) -> Graph:
    members = {
        "app": ("crates/app", (("game", None), ("vectors", "dev"))),
        "game": ("crates/game", (("types", None), ("serde", None))),
        "types": ("crates/clean/types", ()),
        "vectors": ("crates/vectors", (("game", None),)),
    }
    packages = [
        {
            "name": name,
            "id": name,
            "version": "0.1.0",
            "manifest_path": f"/repo/{path}/Cargo.toml",
        }
        for name, (path, _) in members.items()
    ]
    nodes = [
        {
            "id": name,
            "deps": [
                {"pkg": other, "dep_kinds": [{"kind": kind}]}
                for other, kind in edges
            ],
        }
        for name, (_, edges) in members.items()
    ]
    serde = {"name": "serde", "id": "serde", "version": "1.0.229"}
    return read_graph(
        json.dumps({
            "workspace_root": root,
            "workspace_members": list(members),
            "packages": [*packages, {**serde, "source": "registry"}],
            "resolve": {"nodes": [*nodes, {"id": "serde"}]},
        })
    )


def test_cargo_metadata_names_the_first_node_without_a_package() -> None:
    source = json.dumps({
        "packages": [{"id": "app", "name": "app"}],
        "resolve": {"nodes": [{"id": "app"}, {"id": "z"}, {"id": "a"}]},
    })
    with pytest.raises(IncompleteGraphError) as failure:
        _ = read_graph(source)
    assert failure.value.node == "z"


FILES = (
    ("crates/game/src/lib.rs", 10),
    ("crates/game/src/production.rs", 25),
    ("crates/clean/types/src/lib.rs", 7),
    ("crates/gamepad/src/lib.rs", 9),
    ("crates/game/src/tests.rs", 20),
    ("crates/game/src/test_target.rs", 20),
    ("crates/game/tests/entry.rs", 20),
)


def test_the_crates_are_the_app_s_normal_and_build_workspace_closure() -> None:
    assert binary(graph("/repo")) == (
        "crates/app",
        "crates/clean/types",
        "crates/game",
    )


def test_each_crate_sums_its_own_src_files_only() -> None:
    directories = ("crates/app", "crates/clean/types", "crates/game")
    packages = tuple(
        Package(name=path.rsplit("/", 1).pop(), path=PurePosixPath(path))
        for path in directories
    )
    measurements: dict[str, tuple[str, Counts]] = {
        path: (
            "Rust",
            {"lines": code, "code": code, "comments": 0, "blanks": 0},
        )
        for path, code in FILES
    }
    files = tagged(
        tuple(measurements),
        measurements,
        packages,
        ("crates/game/src/test_target.rs",),
    )
    lines = counted(files, directories)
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
    assert "engine change -3 since e439baad5" in lines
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


def test_without_a_revision_it_names_the_total_alone() -> None:
    text = report(FrozenOrderedDict({"crates/game": 61_000}), None)
    *_, last = text.splitlines()
    assert last == "engine total 61000"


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
        locked = run("cargo", "generate-lockfile", "--offline", cwd=str(root))
    except FileNotFoundError:
        pytest.skip("cargo is not installed")
    assert locked.returncode == 0, locked.stderr
    git(str(root), "init", "--quiet").check_returncode()


def test_a_checkout_reached_through_a_symlink_finds_its_crates(
    tmp_path: Path,
) -> None:
    real = tmp_path / "real"
    workspace(real)
    link = tmp_path / "link"
    link.symlink_to(real, target_is_directory=True)
    assert tuple(counts(link, "true")) == ("crates/app", "crates/game")


def test_worktree_paths_include_new_files_and_skip_deleted_and_redirected_files(
    tmp_path: Path,
) -> None:
    root = tmp_path / "workspace"
    workspace(root)
    actual = root / "crates/app/src"
    outside = tmp_path / "outside"
    outside.mkdir()
    _ = (outside / "main.rs").write_text("fn main() {}")
    git(str(root), "add", ".").check_returncode()
    (actual / "main.rs").unlink()
    actual.rmdir()
    actual.symlink_to(outside, target_is_directory=True)
    (root / "crates/game/src/lib.rs").unlink()
    _ = (root / "changed.rs").write_text("fn changed() {}")
    paths = worktree_paths(root)
    assert "changed.rs" in paths
    assert "crates/app/src/main.rs" not in paths
    assert "crates/game/src/lib.rs" not in paths


def test_a_set_without_the_app_refuses() -> None:
    assert no_app(("crates/app", "crates/game"), "/repo") is None
    assert no_app((), "/repo") is not None
    assert no_app(binary(graph("/elsewhere")), "/elsewhere") is not None


def test_only_the_pinned_scc_runs() -> None:
    pin = pinned("UV=0.13.8\nSCC=4.1.0\nRUFF=0.17.6\n")
    assert pin == "4.1.0"
    assert wrong_scc("scc version 4.1.0\n", pin) is None
    assert wrong_scc("scc version 3.5.0\n", pin) is not None
    assert wrong_scc("", pin) is not None
    assert wrong_scc("scc version 4.1.0\n", pinned("UV=0.13.8\n")) is not None


@pytest.mark.parametrize(("lines", "expected"), [("1e0", 1), ("01", None)])
def test_scc_count_grammar_and_refusal(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    lines: str,
    expected: int | None,
) -> None:
    def scc_output(
        *command: str, **_options: object
    ) -> CompletedProcess[bytes]:
        csv = f"Language,Provider,Lines,Code,Comments,Blanks\nRust,lib.rs,{lines},1,0,0\n"
        return CompletedProcess(command, 0, csv.encode(), b"")

    monkeypatch.setattr(inventory, "output", scc_output)
    if expected is None:
        with pytest.raises(SystemExit, match="scc"):
            _ = inventory.measured(tmp_path, "scc", ["lib.rs"])
    else:
        assert inventory.measured(tmp_path, "scc", ["lib.rs"]) == {
            "lib.rs": (
                "Rust",
                {"lines": expected, "code": 1, "comments": 0, "blanks": 0},
            )
        }
