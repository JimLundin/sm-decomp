from json import dumps
from os import fsdecode, utime
from pathlib import Path, PurePosixPath
from sys import executable
from typing import Final
lazy from collections.abc import Callable

import pytest
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSequence,
)
from std.record import amend, to
from std.result import Err, Ok

from sm_tools.core.ci.replay_data import INSTALLED
from sm_tools.core.ci.replay_selection import BASELINE, INDEX
from sm_tools.core.faults.check_mutants import (
    DOMAINS,
    MANIFEST,
    PLAYED_RUNNER,
    Coverage,
    Fault,
    Manifest,
    Replay,
    SourceKey,
    catalogue_rules,
    detected,
    rule_coverage,
    source_path,
    validate_coverage,
)
from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application import repository_data
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.engine_runner import (
    ArtifactSelectionError,
    CargoBuildError,
)
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.faults import check_mutants
from sm_tools.shell.interfaces.faults.check_mutants import (
    CRASHES,
    Build,
    FrozenInputs,
    SelectableTree,
    build_executable,
    capture,
    catalogue_specs,
    coverage_inputs,
    fault_manifest,
    receipt,
    receipt_of,
    replay_result,
    replay_selectable,
    scratch_files,
    sync_tree,
)
from tests.checkout import indexed_checkout
from tests.faults.outcomes import (
    ReplayFixture,
    bare_refusal,
    outcome,
    replay_bin,
)
from tests.samples import sample


def roster() -> FrozenList[Fault]:
    return fault_manifest((ROOT / MANIFEST).read_text(encoding="utf-8")).faults


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    _ = path.write_text(text, encoding="utf-8")


def test_replay_checks_only_features_built_for_the_selected_target(
    tmp_path: Path,
) -> None:
    write(tmp_path / "src/lib.rs", "")
    write(tmp_path / "shared/src/lib.rs", "")
    write(
        tmp_path / "shared/Cargo.toml",
        """[package]
name = "shared"
version = "1.0.0"
[features]
active = []
inactive = []
""",
    )
    manifest = """[package]
name = "verify"
version = "1.0.0"
edition = "2024"
[workspace]
[dependencies]
shared = { path = "shared", features = ["active"] }
[target.'cfg(loom)'.dependencies]
shared = { path = "shared", features = ["inactive"] }
"""
    path = tmp_path / "Cargo.toml"
    write(path, manifest)
    measured = FrozenOrderedSet.of(
        check_mutants.replay_dependencies(tmp_path, locked=False)
    )
    assert "shared v1.0.0 (shared) [active]" in measured
    assert measured == FrozenOrderedSet.of(
        check_mutants.replay_dependencies(tmp_path, locked=True)
    )

    write(path, manifest.replace('"active"', '"inactive"'))
    changed = FrozenOrderedSet.of(
        check_mutants.replay_dependencies(tmp_path, locked=True)
    )
    assert "shared v1.0.0 (shared) [inactive]" in changed
    assert measured != changed


def test_rule_inventory_includes_entries_without_a_fault_or_case(
    tmp_path: Path,
) -> None:
    specs = tmp_path / "docs/behaviours"
    write(
        tmp_path / "docs/architecture/domains.toml",
        '[[model]]\nname = "world-blocks"\n',
    )
    write(specs / "world/uncatalogued.md", "### FutureRule\n")
    write(
        specs / "world/world-blocks.md",
        "### Closure\n### 2.1 A heading\n```\n### Example\n```\n### Untested\n",
    )
    write(specs / "research/world/world-blocks.decode.md", "### Notes\n")
    found = catalogue_rules(catalogue_specs(tmp_path))
    assert found == Ok(
        FrozenList("world-blocks/Closure", "world-blocks/Untested")
    )
    with (specs / "world/world-blocks.md").open("a", encoding="utf-8") as spec:
        _ = spec.write("### Untested\n")
    documents = catalogue_specs(tmp_path)
    assert isinstance(catalogue_rules(documents), Err)


def test_registered_model_needs_one_spec_across_areas(tmp_path: Path) -> None:
    specs = tmp_path / "docs/behaviours"
    write(
        tmp_path / "docs/architecture/domains.toml",
        '[[model]]\nname = "world-blocks"\n',
    )
    write(specs / "research/world/world-blocks.decode.md", "### Notes\n")
    with pytest.raises(ValueError, match="no behaviour spec for world-blocks"):
        _ = FrozenList.of(catalogue_specs(tmp_path))

    for area in ("game", "world"):
        write(specs / area / "world-blocks.md", "### Closure\n")
    with pytest.raises(
        ValueError, match="duplicate behaviour spec world-blocks"
    ):
        _ = FrozenList.of(catalogue_specs(tmp_path))


def kill_block(entry: Fault) -> FrozenList[str]:
    replay = f"TIMING replay case={entry.case} seconds=0.100000"
    return FrozenList(
        replay,
        f"KILLED {entry.name}: {entry.case} difference",
        f"TIMING restoration fault={entry.name} seconds=0.100000",
        "TIMING input-check seconds=0.100000",
        "TIMING compilation seconds=0.100000",
        replay,
        "TIMING input-check seconds=0.100000",
        f"RESTORED PASS {entry.case}",
    )


def test_rule_credit_requires_its_assigned_fault_and_complete_receipt() -> None:
    fault = Fault(
        name="contact",
        responsibility="played",
        file=SourceKey(PLAYED_RUNNER),
        before="old",
        after="new",
        case="steam/0-200",
        rule="PuffTouches",
    )
    placement = amend(fault, to(Fault, name="placement", rule="VentPlaced"))
    unassigned = amend(fault, to(Fault, name="unassigned", rule=None))

    def report(logs: OrderedSequence[str]) -> FrozenList[str]:
        return rule_coverage(
            FrozenList("PuffTouches", "PuffReach", "VentPlaced"),
            faults=FrozenList(fault, placement, unassigned),
            logs=logs,
        )

    contact = kill_block(fault)
    other = kill_block(amend(placement, to(Fault, case="other/0-200")))
    _, _, other_restoration, *_ = other
    *_, other_resumed, _, _ = other
    *_, contact_pass = contact
    expected = (
        "PuffTouches: unknown",
        "PuffReach: unknown",
        "VentPlaced: unknown",
        "Unassigned faults: 1",
    )
    for label, lines in FrozenOrderedDict.of({
        "swapped restoration and resumed case": (
            *contact[:2],
            other_restoration,
            other_resumed,
            contact_pass,
        ),
        "wrong restoration fault": (
            *contact[:2],
            other_restoration,
            *contact[3:],
        ),
        "wrong resumed case": (*contact[:5], other_resumed, *contact[6:]),
        "wrong kill name": kill_block(amend(fault, to(Fault, name="contacts"))),
        "unassigned": kill_block(unassigned),
        "orphaned pass": contact[-1:],
        "missing restoration": (*contact[:2], *contact[3:]),
        "missing resumed replay": (*contact[:5], *contact[6:]),
        "duplicate kill": (*contact[:2], *contact[1:]),
        "duplicate restoration": (*contact[:3], *contact[2:]),
        "duplicate resumed replay": (*contact[:6], *contact[5:]),
        "duplicate pass": (*contact, *contact[-1:]),
    }).items():
        assert report(FrozenList("\n".join(lines))) == expected, label
    assert report(FrozenList("\n".join(contact[:-1]), contact_pass)) == expected
    assert report(
        FrozenList("\n".join((*contact, *kill_block(unassigned))))
    ) == (
        "PuffTouches: killed through contact",
        *expected[1:],
    )


@pytest.mark.parametrize(
    ("cached", "stamped", "status"),
    FrozenList(
        (False, None, 2),
        (True, None, 3),
        (True, "asset_sha256 = 'old'\n", 3),
    ),
)
def test_selectable_refuses_missing_or_stale_cache_before_loading_manifest(
    tmp_path: Path,
    *,
    cached: bool,
    stamped: str | None,
    status: int,
) -> None:
    environment = (
        FrozenOrderedDict.of({"SM_CACHE": "cache"})
        if cached
        else FrozenOrderedDict[str, str]()
    )
    if stamped is not None:
        write(tmp_path / INSTALLED, stamped)
    assert (
        check_mutants.replay_faults(tmp_path, environment=environment) == status
    )


def test_selection_preserves_manifest_order_and_original_switches(
    tmp_path: Path,
) -> None:
    root = indexed_checkout(tmp_path / "source")
    inputs, loaded = check_mutants.prepared(root)
    assert inputs.files.get(root / MANIFEST) == (ROOT / MANIFEST).read_bytes()
    assert len(loaded.select()) == len(loaded.faults)
    first, second, *_ = loaded.faults
    pair = amend(second, to(Fault, case=first.case))
    extra = amend(first, to(Fault, name="unrelated", case="another/case"))
    manifest = amend(
        loaded, to(Manifest, faults=FrozenList(first, extra, pair))
    )
    assert FrozenList.of(manifest.select(case=first.case).items()) == (
        (1, first),
        (3, pair),
    )
    assert FrozenList.of(manifest.select(name=pair.name).items()) == (
        (3, pair),
    )
    assert not manifest.select(name="missing")


def test_the_build_and_two_selectors_are_mutually_exclusive() -> None:
    for args in (
        ("build", "--name", "zero"),
        ("--case", "audio/example", "build"),
        ("--name", "zero", "--case", "audio/example"),
    ):
        with pytest.raises(SystemExit) as stopped:
            _ = check_mutants.fault_arguments(args)
        assert stopped.value.code == 2


def selectable_fixture(
    folder: Path,
    *,
    calls: Path,
    case: str,
) -> SelectableTree:
    tree = folder / "source"
    tree.mkdir()
    binary = replay_bin(
        folder / "replay",
        calls=calls,
        default=(0, outcome("pass", case)),
        by_selector=FrozenOrderedDict.of({
            "2": (1, outcome("difference", case))
        }),
    )
    build = Build(
        tree=tree, executable=binary, environment=FrozenOrderedDict[str, str]()
    )
    return SelectableTree(
        build=build, frozen=capture(tree, listing=scratch_files)
    )


def test_missing_selectors_stop_before_building(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fabricated_repository(tmp_path)
    loaded = fault_manifest((tmp_path / MANIFEST).read_text())
    for args in (("--case", "audio/unassigned"), ("--name", "absent")):
        parsed = check_mutants.fault_arguments(args)
        assert (
            check_mutants.run_selectable(
                tmp_path,
                inputs=FrozenInputs(files=FrozenOrderedDict()),
                loaded=loaded,
                selection=parsed,
            )
            == 2
        )
        assert "run list" in capsys.readouterr().err


def test_fault_selection_builds_the_whole_roster_and_runs_one_switch(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fabricated_repository(tmp_path)
    original = fault_manifest((tmp_path / MANIFEST).read_text())
    fault, other = original.faults
    selected = amend(original, to(Manifest, faults=FrozenList(other, fault)))
    frozen = FrozenInputs(files=FrozenOrderedDict())
    calls = tmp_path / "replay-calls.log"
    selectable = selectable_fixture(tmp_path, calls=calls, case=fault.case)

    def builder[V](
        root: Path,
        *,
        inputs: FrozenInputs,
        loaded: Manifest,
        use: Callable[[SelectableTree], V],
    ) -> V:
        assert inputs == frozen
        assert loaded == selected
        assert root == ROOT
        return use(selectable)

    assert (
        check_mutants.build_selectable(
            ROOT, inputs=frozen, loaded=selected, builder=builder
        )
        == 0
    )
    assert not calls.exists()
    assert "TIMING selectable build" in capsys.readouterr().out

    def run(*args: str) -> int:
        parsed = check_mutants.fault_arguments(args)
        return check_mutants.run_selectable(
            ROOT,
            inputs=frozen,
            loaded=selected,
            builder=builder,
            selection=parsed,
        )

    assert run("--case", fault.case) == 0
    assert run("--name", fault.name) == 0
    assert (
        FrozenList.of(calls.read_text(encoding="utf-8").splitlines())
        == ("", "2", "") * 2
    )
    assert_focused_output(capsys.readouterr().out)


def assert_focused_output(log: str) -> None:
    assert log.count("BASELINE PASS audio/example") == 2
    assert (
        log.count(
            "KILLED zero: audio/example difference at cut 3 on audio.reply0"
        )
        == 2
    )
    assert log.count("RESTORED PASS audio/example") == 2
    assert log.count("1 fault detected and restored") == 2
    assert all(
        detail not in log
        for detail in ("TIMING ", "RECEIPTS ", "SELECTOR OFF ")
    )


def test_list_needs_only_the_index_and_faults(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fabricated_repository(tmp_path)
    write(
        tmp_path / INDEX,
        FABRICATED_INDEX.replace("rules = []", 'rules = ["audio/Sample"]')
        + '[[case]]\nid = "audio/unassigned"\ninputs = "unavailable"\nresponsibilities = ["audio"]\nrules = []\n',
    )
    assert check_mutants.list_cases(FrozenList(), root=tmp_path) == 0
    assert capsys.readouterr().out.splitlines() == [
        "audio/example\tzero",
        "audio/unassigned\tno assigned faults",
        "run played --diagnostic row-1/0-9\tstale",
    ]
    selector = "row-1/0-9"
    assert (
        check_mutants.list_cases(
            FrozenList(selector),
            root=tmp_path,
        )
        == 0
    )
    assert (
        capsys.readouterr().out
        == f"run played --diagnostic {selector}\tstale\n"
    )
    loaded = fault_manifest((tmp_path / MANIFEST).read_text())
    _, played = loaded.faults
    assert FrozenList.of(loaded.select(case=selector).items()) == ((2, played),)
    assert not loaded.select(case="row-1/0-8")
    for query in ("example", "Sample", "zero"):
        assert (
            check_mutants.list_cases(
                FrozenList(query),
                root=tmp_path,
            )
            == 0
        )
        assert capsys.readouterr().out == "audio/example\tzero\n"
    with pytest.raises(SystemExit) as stopped:
        _ = check_mutants.list_cases(
            FrozenList("missing"),
            root=tmp_path,
        )
    assert stopped.value.code == 2


def test_played_witnesses_use_unambiguous_ordered_movie_cuts(
    tmp_path: Path,
) -> None:
    fabricated_repository(tmp_path)
    loaded = fault_manifest((tmp_path / MANIFEST).read_text())
    indexed, played = loaded.faults
    known = coverage_inputs(tmp_path)
    assert validate_coverage(known, faults=loaded.faults) == Ok(None)
    for selector in (
        "row-1/9-1",
        "row-1/0-",
        "row-1/0-18446744073709551616",
        "played row-1 0 9",
        "../row-1/0-9",
    ):
        invalid = (indexed, amend(played, to(Fault, case=selector)))
        result = validate_coverage(known, faults=FrozenList.of(invalid))
        assert isinstance(result, Err)
    write(
        tmp_path / INDEX,
        FABRICATED_INDEX.replace("audio/example", played.case),
    )
    write(
        tmp_path / BASELINE,
        FABRICATED_BASELINE.replace("audio/example", played.case),
    )
    ambiguous = validate_coverage(
        coverage_inputs(tmp_path), faults=FrozenList(played, indexed)
    )
    assert isinstance(ambiguous, Err)
    assert "ambiguous replay ID" in str(ambiguous.error)


def test_the_runner_supplies_replay_data_to_faults_but_not_to_its_build(
    tmp_path: Path,
) -> None:
    command = (
        "from pathlib import Path; from sys import argv; "
        "from sm_tools.shell.interfaces.faults.check_mutants import faults; "
        "raise SystemExit(faults(argv[1:], root=Path.cwd()))"
    )
    environment = FrozenOrderedDict.of({
        "PYTHONPATH": str(ROOT / "tools/src"),
        "SM_REPLAY_DATA": str(tmp_path / "missing-replay-data"),
    })
    replayed = output(executable, "-c", command, cwd=tmp_path, env=environment)
    assert replayed.returncode == 3
    assert replayed.stdout

    build_command = (
        "from pathlib import Path; from sm_tools.shell.interfaces.faults.check_mutants import faults; "
        "\ntry:\n    faults(('build',), root=Path.cwd())\nexcept FileNotFoundError:\n    raise SystemExit(17)"
    )
    built = output(
        executable, "-c", build_command, cwd=tmp_path, env=environment
    )
    assert built.returncode == 17, built.stderr.decode()


def test_check_mutants_no_longer_builds_or_replays() -> None:
    for arguments in ((), ("selectable",), ("build",)):
        with pytest.raises(SystemExit):
            _ = check_mutants.run(FrozenList.of(arguments), root=ROOT)


def artifact(root: Path, built: Path) -> FrozenOrderedDict[str, object]:
    return FrozenOrderedDict.of({
        "reason": "compiler-artifact",
        "package_id": f"path+{(root / 'crates/verify').as_uri()}#0.1.0",
        "profile": FrozenOrderedDict.of({"test": False}),
        "target": FrozenOrderedDict.of({
            "name": "replay",
            "kind": FrozenList("bin"),
        }),
        "executable": str(built),
    })


FAKE_CARGO: Final = """import json, sys
from pathlib import Path
status, output = json.loads(Path(sys.argv[0] + ".json").read_text())[sys.argv[1]]
print(output)
sys.exit(status)
"""


def finishing(
    root: Path,
    status: int,
    rows: OrderedSequence[object],
) -> FrozenOrderedDict[str, str]:
    package = root / "crates/verify"
    metadata = FrozenOrderedDict.of({
        "packages": FrozenList(
            FrozenOrderedDict.of({
                "name": "verify",
                "manifest_path": str(package / "Cargo.toml"),
                "id": f"path+{package.as_uri()}#0.1.0",
            })
        )
    })
    outputs = FrozenOrderedDict.of({
        "metadata": (0, dumps(metadata, default=dict)),
        "build": (status, "\n".join(dumps(row, default=dict) for row in rows)),
    })
    cargo = root / "bin/cargo"
    write(cargo, f"#!{executable}\n{FAKE_CARGO}")
    cargo.chmod(0o755)
    write(cargo.with_name("cargo.json"), dumps(outputs, default=dict))
    return FrozenOrderedDict.of({"CARGO": str(cargo)})


def test_build_failure_cannot_execute_a_stale_artifact(tmp_path: Path) -> None:
    stale = tmp_path / "replay"
    _ = stale.write_bytes(b"stale executable")
    environment = finishing(
        tmp_path,
        101,
        FrozenList(artifact(tmp_path, stale)),
    )
    with pytest.raises(CargoBuildError):
        _ = build_executable(
            tmp_path, target=tmp_path / "build", environment=environment
        )


def test_cargo_reported_artifact_is_required_and_respects_its_location(
    tmp_path: Path,
) -> None:
    replay_binary = tmp_path / "custom-target" / "replay"
    replay_binary.parent.mkdir()
    _ = replay_binary.write_bytes(b"executable")
    built = artifact(tmp_path, replay_binary)
    for rows in (
        (),
        (built, built),
        (
            FrozenOrderedDict.of({
                **built,
                "executable": str(tmp_path / "missing"),
            }),
        ),
    ):
        refused = finishing(tmp_path, 0, FrozenList.of(rows))
        with pytest.raises(ArtifactSelectionError):
            _ = build_executable(
                tmp_path, target=tmp_path / "build", environment=refused
            )
    environment = finishing(
        tmp_path,
        0,
        FrozenList(built),
    )
    found = build_executable(
        tmp_path, target=tmp_path / "build", environment=environment
    )
    assert found == replay_binary.resolve()


def test_a_failed_build_names_the_fault_each_error_is_in(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source = b"fn f() { match ::gamma_rt::active() { /* fault 1 */ 1 => { x }, /* original */ _ => { y } } }"
    write(tmp_path / "src/lib.rs", source.decode())
    error = FrozenOrderedDict.of({
        "reason": "compiler-message",
        "message": FrozenOrderedDict.of({
            "level": "error",
            "message": "cannot find value `x` in this scope",
            "spans": FrozenList(
                FrozenOrderedDict.of({
                    "file_name": "src/lib.rs",
                    "byte_start": source.index(b"x"),
                    "line_start": 1,
                    "is_primary": True,
                })
            ),
        }),
    })
    warning = FrozenOrderedDict.of({
        "reason": "compiler-message",
        "message": FrozenOrderedDict.of({"level": "warning"}),
    })
    environment = finishing(tmp_path, 101, FrozenList(warning, error))
    fault = Fault(
        name="sample",
        responsibility="audio",
        file=SourceKey("src/lib.rs"),
        before="y",
        after="x",
        case="audio/case",
    )
    with pytest.raises(CargoBuildError):
        _ = build_executable(
            tmp_path,
            target=tmp_path / "build",
            faults=FrozenList(fault),
            environment=environment,
        )
    named = "fault sample does not compile: cannot find value `x` in this scope"
    assert capsys.readouterr().err.splitlines() == [f"{named} (src/lib.rs:1)"]


def dirty_repository(tmp_path: Path) -> Path:
    root = tmp_path / "repository"
    _ = output("git", "init", "-q", str(root), cwd=tmp_path, check=True)
    tracked = root / "tracked.rs"
    absent = root / "absent.rs"
    _ = tracked.write_bytes(b"initial\n")
    _ = absent.write_bytes(b"initial\n")
    _ = output("git", "add", "tracked.rs", "absent.rs", cwd=root, check=True)
    _ = tracked.write_bytes(b"dirty\r\n")
    absent.unlink()
    _ = (root / fsdecode(b"config\xff\r.toml")).write_bytes(b"input\n")
    return root


def refuses_then_restores(
    inputs: FrozenInputs,
    root: Path,
    path: Path,
    changed: bytes,
) -> None:
    original = path.read_bytes() if path.exists() else None
    _ = path.write_bytes(changed)
    with pytest.raises(ValueError, check=bare_refusal):
        _ = inputs.check(root)
    if original is None:
        path.unlink()
    else:
        _ = path.write_bytes(original)


def test_frozen_inputs_preserve_dirty_missing_and_untracked_file_states(
    tmp_path: Path,
) -> None:
    root = dirty_repository(tmp_path)
    untracked = root / fsdecode(b"config\xff\r.toml")
    inputs = capture(root)
    assert inputs.check(root)
    for path, changed in (
        (root / "tracked.rs", b"initial\n"),
        (root / "absent.rs", b"appeared\n"),
        (untracked, b"changed\n"),
        (root / "new.rs", b"new\n"),
    ):
        refuses_then_restores(inputs, root, path, changed)
    untracked.unlink()
    with pytest.raises(ValueError, check=bare_refusal):
        _ = inputs.check(root)


def test_synced_tree_rewrites_only_changed_files_and_drops_the_rest(
    tmp_path: Path,
) -> None:
    root, tree = tmp_path / "root", tmp_path / "tree"
    kept, patched = (
        PurePosixPath("crates/kept/lib.rs"),
        PurePosixPath("patched.rs"),
    )
    gone = PurePosixPath("crates/gone/lib.rs")
    write(root / kept, "kept\n")
    write(root / patched, "original\n")
    write(root / gone, "gone\n")
    sync_tree(
        root,
        tree=tree,
        files=FrozenOrderedDict.of({
            kept: b"kept\n",
            patched: b"fault 1\n",
            gone: b"gone\n",
        }),
    )
    built = 1_000_000_000
    for path in scratch_files(tree):
        utime(path, ns=(built, built))
    sync_tree(
        root,
        tree=tree,
        files=FrozenOrderedDict.of({kept: b"kept\n", patched: b"fault 2\n"}),
    )
    assert FrozenOrderedSet.of(scratch_files(tree)) == FrozenOrderedSet(
        tree / kept,
        tree / patched,
    )
    assert not (tree / "crates/gone").exists()
    assert (tree / kept).stat().st_mtime_ns == built
    assert (tree / patched).stat().st_mtime_ns > built
    assert (tree / patched).read_bytes() == b"fault 2\n"


def replay(status: int, output: str, case: str = "audio/example") -> Replay:
    return replay_result(status, output=output, case=case, seconds=0.0)


def failures(
    tmp_path: Path,
    result: tuple[int, str],
    restored: tuple[int, str] | None = None,
    baseline: tuple[int, str] | None = None,
) -> OrderedSequence[str]:
    fault = Fault(
        name="zero",
        responsibility="audio",
        file=SourceKey("source.rs"),
        before="before",
        after="after",
        case="audio/example",
    )
    healthy = (0, outcome("pass"))
    tree = tmp_path / "source"
    tree.mkdir(exist_ok=True)
    calls = tmp_path / "replay-calls.log"
    calls.unlink(missing_ok=True)
    binary = replay_bin(
        tmp_path / "replay",
        calls=calls,
        fixture=ReplayFixture(
            by_call=FrozenList(
                baseline or healthy,
                result,
                restored or healthy,
            )
        ),
    )
    return replay_selectable(
        Build(
            tree=tree,
            executable=binary,
            environment=FrozenOrderedDict[str, str](),
        ),
        faults=FrozenOrderedDict.of({1: fault}),
        frozen=capture(tree, listing=scratch_files),
        workers=1,
    )


def exercise(
    tmp_path: Path,
    result: tuple[int, str],
    restored: tuple[int, str] | None = None,
) -> bool:
    return not failures(tmp_path, result, restored)


def test_each_failure_is_named_by_its_fault_or_baseline_case(
    tmp_path: Path,
) -> None:
    difference = (1, outcome("difference"))
    survived = (0, outcome("pass"))
    assert failures(tmp_path, survived) == (
        "SURVIVED zero: audio/example status=pass exit=0",
    )
    assert failures(tmp_path, difference, difference) == (
        "NOT RESTORED zero: audio/example",
    )
    assert failures(tmp_path, difference, None, difference) == (
        "BASELINE FAILED audio/example",
    )


def test_failed_floor_keeps_the_native_reason_and_reproduction(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    message = "replay baseline: Digest\nReproduce with run case audio/example"
    killed = (1, outcome("difference"))
    assert failures(tmp_path, killed, baseline=(1, message))
    assert message in capsys.readouterr().out
    assert failures(tmp_path, killed, restored=(1, message))
    assert message in capsys.readouterr().out


def test_a_failed_fault_run_ends_with_the_line_naming_its_failures(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    loaded = Manifest(
        faults=FrozenList.of(
            Fault(
                name=f"fault{index}",
                responsibility="audio",
                file=SourceKey("source.rs"),
                before="old",
                after="new",
                case="case",
            )
            for index in range(7)
        ),
        callers=FrozenOrderedDict(),
    )

    tree = tmp_path / "source"
    tree.mkdir()
    binary = replay_bin(
        tmp_path / "replay",
        calls=tmp_path / "replay-calls.log",
        default=(0, outcome("pass", "case")),
    )
    empty = FrozenInputs(files=FrozenOrderedDict())

    def building(
        root: Path,
        *,
        inputs: FrozenInputs,
        loaded: Manifest,
        use: Callable[[SelectableTree], OrderedSequence[str]],
    ) -> OrderedSequence[str]:
        assert root == ROOT
        assert inputs == empty
        assert len(loaded.faults) == 7
        build = Build(
            tree=tree,
            executable=binary,
            environment=FrozenOrderedDict[str, str](),
        )
        return use(
            SelectableTree(
                build=build, frozen=capture(tree, listing=scratch_files)
            )
        )

    assert (
        check_mutants.run_selectable(
            ROOT, inputs=empty, loaded=loaded, builder=building
        )
        == 1
    )
    *_, last = capsys.readouterr().out.splitlines()
    assert last == (
        "Failed 7: SURVIVED fault0: case status=pass exit=0; "
        "SURVIVED fault1: case status=pass exit=0; "
        "SURVIVED fault2: case status=pass exit=0; "
        "SURVIVED fault3: case status=pass exit=0; "
        "SURVIVED fault4: case status=pass exit=0; 2 more"
    )


def test_only_production_adapters_are_allowed() -> None:
    for name in (
        "crates/game/src/production.rs",
        "crates/game/src/production/movement.rs",
        "crates/game/src/production/played/intro/playback.rs",
        PLAYED_RUNNER,
        "crates/verify/src/replay/played/platform.rs",
    ):
        assert source_path(name) == Ok(PurePosixPath(name))
    for refused in (
        "crates/clean/types/src/lib.rs",
        "crates/game/src/tick.rs",
        "crates/verify/src/replay/hud.rs",
        "crates/game/src/production_other/audio.rs",
        "crates/game/src/frame_other/intro_script.rs",
        "crates/game/src/production/../production.rs",
    ):
        assert isinstance(source_path(refused), Err)


def test_any_reported_difference_data_failure_or_crash_kills(
    tmp_path: Path,
) -> None:
    for result in (
        (1, "replay: " + outcome("difference")),
        (1, outcome("data-failure")),
        (1, outcome("checkpoint-failure")),
        (101, outcome("pass")),
        (-11, ""),
        (-6, ""),
    ):
        assert exercise(tmp_path, result), result


def test_a_pass_an_unsupported_case_or_another_case_cannot_kill(
    tmp_path: Path,
) -> None:
    for result in (
        (0, outcome("pass")),
        (1, outcome("unsupported")),
        (1, ""),
        (1, outcome("difference", case="another/case")),
        (-9, ""),
        (-9, outcome("difference")),
    ):
        assert not exercise(tmp_path, result), result


def test_restored_baseline_must_pass(tmp_path: Path) -> None:
    difference = (1, outcome("difference"))
    assert not exercise(tmp_path, difference, difference)


def test_restored_pass_must_keep_receipt_identity(tmp_path: Path) -> None:
    for before, after in (
        ("cuts = 3", "cuts = 4"),
        ("restorations = 2", "restorations = 1"),
        ('observation_sha256 = "original"', 'observation_sha256 = "changed"'),
    ):
        restored = (0, outcome("pass").replace(before, after))
        difference = (1, outcome("difference"))
        assert not exercise(tmp_path, difference, restored), after


def test_fault_row_rejects_unknown_fields() -> None:
    source = (ROOT / MANIFEST).read_text(encoding="utf-8")
    extra = source.replace("[[fault]]", '[[fault]]\nextra = "unexpected"', 1)
    with pytest.raises(ValueError, check=bare_refusal):
        _ = fault_manifest(extra)


def test_supported_responsibilities_cannot_lose_faults() -> None:
    faults = roster()
    known = coverage_inputs(ROOT)
    assert validate_coverage(known, faults=faults) == Ok(None)
    for owner in FrozenOrderedSet.of(fault.responsibility for fault in faults):
        kept = FrozenList.of(
            fault for fault in faults if fault.responsibility != owner
        )
        assert isinstance(validate_coverage(known, faults=kept), Err)
    first, *rest = faults
    for changed in (
        amend(first, to(Fault, responsibility="contact")),
        amend(first, to(Fault, case="blocks/missing-requests")),
        amend(first, to(Fault, rule="samus-movement/DoesNotExist")),
        amend(first, to(Fault, rule="shared-random/AdvanceRandom")),
    ):
        result = validate_coverage(known, faults=FrozenList(changed, *rest))
        assert isinstance(result, Err)


def test_every_case_rule_is_a_catalogue_entry() -> None:
    faults = roster()
    known = coverage_inputs(ROOT)
    declared = FrozenOrderedSet.of(
        rule for case in known.cases.values() for rule in case.rules
    )
    missing = min(
        declared - FrozenOrderedSet.of(fault.rule for fault in faults)
    )
    published = FrozenList.of(rule for rule in known.rules if rule != missing)
    result = validate_coverage(
        amend(known, to(Coverage, rules=published)), faults=faults
    )
    assert isinstance(result, Err)


def test_every_anchor_names_one_place_in_its_source() -> None:
    for fault in roster():
        source = (ROOT / fault.file).read_bytes()
        assert source.count(fault.before.encode()) == 1, fault.name


def fabricated_repository(root: Path) -> None:
    fabricate_coverage(root)
    write(
        root / MANIFEST,
        "\n".join((
            "[[fault]]",
            'name = "zero"',
            'responsibility = "audio"',
            'file = "crates/game/src/production.rs"',
            'before = "measured"',
            'after = "zero"',
            'case = "audio/example"',
            "[[fault]]",
            'name = "stale"',
            'responsibility = "played"',
            f'file = "{PLAYED_RUNNER}"',
            'before = "pad"',
            'after = "stale"',
            'case = "row-1/0-9"',
            "",
        )),
    )
    write(root / PLAYED_RUNNER, sample("held_pad"))


FABRICATED_INDEX: Final = """format = 2
engine_api = "production-v1"
observation_schema = "semantic-v1"
[[case]]
id = "audio/example"
inputs = "unavailable"
responsibilities = ["audio"]
rules = []
"""
FABRICATED_BASELINE: Final = """format = 1
[[case]]
id = "audio/example"
claim = "behaviour"
expected = { status = "pass" }
"""


def fabricate_coverage(root: Path) -> None:
    write(root / INDEX, FABRICATED_INDEX)
    write(root / BASELINE, FABRICATED_BASELINE)
    write(root / DOMAINS, "")


def test_manifest_validation_checks_anchors_without_building(
    tmp_path: Path,
) -> None:
    fabricated_repository(tmp_path)
    source = tmp_path / "crates/game/src/production.rs"
    for text, unique in (
        (sample("elapsed_measured"), True),
        (sample("elapsed_sampled"), False),
        (sample("ambiguous_measurements"), False),
    ):
        write(source, text)
        if unique:
            assert (
                check_mutants.run(
                    FrozenList("validate"),
                    root=tmp_path,
                )
                == 0
            )
        else:
            with pytest.raises(ValueError, check=bare_refusal):
                _ = check_mutants.run(
                    FrozenList("validate"),
                    root=tmp_path,
                )


def test_manifest_keeps_each_spelling_of_the_same_source(
    tmp_path: Path,
) -> None:
    fabricated_repository(tmp_path)
    source = "crates/game/src/production.rs"
    alternate = f"./{source}"
    raw = (tmp_path / MANIFEST).read_text()
    runtime_callers = f'[runtime_callers]\n"{alternate}" = ["first"]\n"{source}" = ["second"]\n'
    original = fault_manifest(raw + runtime_callers)
    aliased = fault_manifest(raw.replace(source, alternate) + runtime_callers)
    assert FrozenList.of(original.callers.items()) == (
        (
            alternate,
            FrozenList("first"),
        ),
        (
            source,
            FrozenList("second"),
        ),
    )
    assert aliased.callers == original.callers
    original_fault, *_ = original.faults
    aliased_fault, *_ = aliased.faults
    assert original_fault.file == source
    assert aliased_fault.file == alternate


def test_a_source_that_resolves_outside_its_owners_is_refused(
    tmp_path: Path,
) -> None:
    fabricated_repository(tmp_path)
    outside = tmp_path / "crates/other/src/lib.rs"
    write(outside, sample("elapsed_measured"))
    adapter = tmp_path / "crates/game/src/production.rs"
    adapter.parent.mkdir(parents=True)
    adapter.symlink_to(outside)
    with pytest.raises(ValueError, check=bare_refusal):
        _ = check_mutants.run(
            FrozenList("validate"),
            root=tmp_path,
        )
    adapter.unlink()
    write(adapter, sample("elapsed_measured"))
    owned = tmp_path / "crates/game/src/production/owned.rs"
    write(
        tmp_path / MANIFEST,
        (tmp_path / MANIFEST).read_text()
        + '[runtime_callers]\n"crates/game/src/production/owned.rs" = ["f"]\n',
    )
    owned.parent.mkdir(parents=True, exist_ok=True)
    owned.symlink_to(outside)
    with pytest.raises(ValueError, check=bare_refusal):
        _ = check_mutants.run(
            FrozenList("validate"),
            root=tmp_path,
        )


def test_a_fault_in_the_exact_encoder_is_owned(tmp_path: Path) -> None:
    fabricated_repository(tmp_path)
    manifest = tmp_path / MANIFEST
    write(
        manifest,
        manifest.read_text().replace(
            'file = "crates/game/src/production.rs"',
            'file = "crates/game/src/exact/light.rs"',
        ),
    )
    write(tmp_path / "crates/game/src/exact/light.rs", sample("lit_measured"))
    assert (
        check_mutants.run(
            FrozenList("validate"),
            root=tmp_path,
        )
        == 0
    )


def test_a_fault_in_the_content_loader_is_owned(tmp_path: Path) -> None:
    fabricated_repository(tmp_path)
    manifest = tmp_path / MANIFEST
    write(
        manifest,
        manifest.read_text().replace(
            'file = "crates/game/src/production.rs"',
            'file = "crates/game/src/content/loader.rs"',
        ),
    )
    write(
        tmp_path / "crates/game/src/content/loader.rs", sample("set_measured")
    )
    assert (
        check_mutants.run(
            FrozenList("validate"),
            root=tmp_path,
        )
        == 0
    )


def test_a_baseline_case_without_an_expected_outcome_stops_validation(
    tmp_path: Path,
) -> None:
    baseline = tmp_path / "baseline.toml"
    committed = ROOT / "scenarios/replay/baseline.toml"
    write(baseline, committed.read_text() + '[[case]]\nid = "audio/other"\n')
    with pytest.raises(RepositoryDataError):
        _ = repository_data.baseline(baseline)


def played_report(stop: str, row: str = "row-1") -> str:
    held = 9 if stop == "End" else 4
    return f'PLAYED_ALONE row={row} start=0 held={held} stop={stop} seed_held=["energy"]\n'


def test_a_played_run_kills_on_any_difference_or_data_failure() -> None:
    case = "row-1/0-9"
    stopped = played_report('At(Difference { cut: 5, field: "camera.x" })')
    ended = receipt(played_report("End"), case=case)
    assert ended is not None
    assert ended.passed
    observed: FrozenOrderedDict[str, object] = FrozenOrderedDict.of({
        "id": case,
        "report": stopped.strip(),
        "outcome": FrozenOrderedDict.of({"status": "difference"}),
    })
    assert receipt(stopped, case=case) == receipt_of(
        observed, status="difference", location=" at cut 5 on camera.x"
    )
    for printed in (
        played_report("End", row="row-2"),
        played_report("End").replace("held=9", "held=1"),
        played_report("End") * 2,
        "",
    ):
        assert receipt(printed, case=case) is None
    fault = Fault(
        name="stale",
        responsibility="played",
        file=SourceKey(PLAYED_RUNNER),
        before="controller.held",
        after="stale.held",
        case=case,
    )

    def played(status: int, output: str) -> Replay:
        return replay(status, output, case)

    for result, killed in (
        (played(0, stopped), True),
        (
            played(1, sample("data_failure")),
            True,
        ),
        (
            played(
                0,
                played_report(
                    'At(DataFailure { cut: Some(5), source: "pad" })'
                ),
            ),
            True,
        ),
        (played(0, played_report("At(CheckpointFailure { cut: 5 })")), True),
        (
            played(
                0,
                played_report(
                    'At(Unsupported { cut: Some(5), dependency: "camera.x" })'
                ),
            ),
            False,
        ),
        (played(0, played_report("End")), False),
    ):
        found = (
            detected(fault, replay=result, crashes=CRASHES).value is not None
        )
        assert found == killed, result


def test_a_played_startup_result_other_than_a_data_failure_is_invalid() -> None:
    fault = Fault(
        name="stale",
        responsibility="played",
        file=SourceKey(PLAYED_RUNNER),
        before="controller.held",
        after="stale.held",
        case="row-1/0-9",
    )
    startup = sample("unsupported")
    found = detected(
        fault, replay=replay(1, startup, fault.case), crashes=CRASHES
    )
    assert found.value is None
    first_line, *_ = found.lines
    assert first_line.startswith("INVALID stale: "), found.lines
