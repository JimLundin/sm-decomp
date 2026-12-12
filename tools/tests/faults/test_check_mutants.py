import json
import os
import re
from dataclasses import replace
from pathlib import Path, PurePosixPath
lazy from collections.abc import Callable, Iterator, Mapping, Sequence

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Ok

from sm_tools.ci.core.replay_data import INSTALLED, PINS, stamp
from sm_tools.core.engine_runner import ArtifactSelectionError
from sm_tools.faults.core.check_mutants import (
    MANIFEST,
    PLAYED_RUNNER,
    Coverage,
    Fault,
    Manifest,
    Replay,
    ReplayCase,
    catalogue_rules,
    detected,
    rule_coverage,
    source_path,
    validate_coverage,
)
from sm_tools.faults.shell import check_mutants
from sm_tools.faults.shell.check_mutants import (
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
from sm_tools.shell import process, repository_data, run
from sm_tools.shell.checkout import ROOT
from tests.faults.outcomes import outcome, refusal


def roster() -> FrozenList[Fault]:
    return fault_manifest((ROOT / MANIFEST).read_text(encoding="utf-8")).faults


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    _ = path.write_text(text, encoding="utf-8")


def test_rule_inventory_includes_entries_without_a_fault_or_case(
    tmp_path: Path,
) -> None:
    specs = tmp_path / "docs/behaviours"
    write(
        tmp_path / "docs/architecture/domains.toml",
        '[[model]]\nname = "world-blocks"\n',
    )
    write(specs / "uncatalogued.md", "### FutureRule\n")
    write(
        specs / "world-blocks.md",
        "### Closure\n### 2.1 A heading\n```\n### Example\n```\n### Untested\n",
    )
    write(specs / "world-blocks.decode.md", "### Notes\n")
    found = catalogue_rules(catalogue_specs(tmp_path))
    assert found == Ok(("world-blocks/Closure", "world-blocks/Untested"))
    with (specs / "world-blocks.md").open("a", encoding="utf-8") as spec:
        _ = spec.write("### Untested\n")
    assert "duplicate catalogue entry" in refusal(
        catalogue_rules(catalogue_specs(tmp_path))
    )


def kill_block(entry: Fault) -> FrozenList[str]:
    replay = f"TIMING replay case={entry.case} seconds=0.100000"
    return FrozenList((
        replay,
        f"KILLED {entry.name}: {entry.case} difference",
        f"TIMING restoration fault={entry.name} seconds=0.100000",
        "TIMING input-check seconds=0.100000",
        "TIMING compilation seconds=0.100000",
        replay,
        "TIMING input-check seconds=0.100000",
        f"RESTORED PASS {entry.case}",
    ))


def test_rule_credit_requires_its_assigned_fault_and_complete_receipt() -> None:
    fault = Fault(
        name="contact",
        responsibility="played",
        file=PLAYED_RUNNER,
        before="old",
        after="new",
        case="played steam 0 200",
        rule="PuffTouches",
    )
    placement = replace(fault, name="placement", rule="VentPlaced")
    unassigned = replace(fault, name="unassigned", rule=None)

    def report(logs: Sequence[str]) -> FrozenList[str]:
        return rule_coverage(
            ("PuffTouches", "PuffReach", "VentPlaced"),
            faults=(fault, placement, unassigned),
            logs=logs,
        )

    contact = kill_block(fault)
    other = kill_block(replace(placement, case="played other 0 200"))
    (other_restoration,) = other[2:3]
    (other_resumed,) = other[5:6]
    *_, contact_pass = contact
    expected = (
        "PuffTouches: unknown",
        "PuffReach: unknown",
        "VentPlaced: unknown",
        "Unassigned faults: 1",
    )
    for label, lines in {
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
        "wrong kill name": kill_block(replace(fault, name="contacts")),
        "unassigned": kill_block(unassigned),
        "orphaned pass": contact[-1:],
        "missing restoration": (*contact[:2], *contact[3:]),
        "missing resumed replay": (*contact[:5], *contact[6:]),
        "duplicate kill": (*contact[:2], *contact[1:]),
        "duplicate restoration": (*contact[:3], *contact[2:]),
        "duplicate resumed replay": (*contact[:6], *contact[5:]),
        "duplicate pass": (*contact, *contact[-1:]),
    }.items():
        assert report(("\n".join(lines),)) == expected, label
    assert report(("\n".join(contact[:-1]), contact_pass)) == expected
    assert report(("\n".join((*contact, *kill_block(unassigned))),)) == (
        "PuffTouches: killed through contact",
        *expected[1:],
    )


def use_current_cache(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    write(tmp_path / INSTALLED, stamp(PINS))
    monkeypatch.setenv("SM_CACHE", str(tmp_path / "cache"))


@pytest.mark.parametrize(
    ("cached", "stamped", "status"),
    [(False, None, 2), (True, None, 3), (True, "asset_sha256 = 'old'\n", 3)],
)
def test_selectable_refuses_missing_or_stale_cache_before_loading_manifest(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    cached: bool,
    stamped: str | None,
    status: int,
) -> None:
    monkeypatch.delenv("SM_CACHE", raising=False)
    if cached:
        monkeypatch.setenv("SM_CACHE", "cache")
    if stamped is not None:
        write(tmp_path / INSTALLED, stamped)
    assert check_mutants.replay_faults(tmp_path) == status


def test_run_faults_uses_the_selectable_runner(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    use_current_cache(tmp_path, monkeypatch)
    raw = (ROOT / MANIFEST).read_bytes()
    loaded = fault_manifest(raw.decode())
    frozen = FrozenInputs(files=FrozenOrderedDict({ROOT / MANIFEST: raw}))
    calls: list[tuple[Path, FrozenInputs, Manifest]] = []

    def captured(root: Path) -> FrozenInputs:
        assert root == ROOT
        return frozen

    def selectable(
        root: Path, *, inputs: FrozenInputs, loaded: Manifest
    ) -> int:
        calls.append((root, inputs, loaded))
        return 1

    def never_built(root: Path, *, target: Path) -> Path:
        raise AssertionError((root, target))

    monkeypatch.setattr(check_mutants, "capture", captured)
    monkeypatch.setattr(check_mutants, "build_executable", never_built)
    monkeypatch.setattr(check_mutants, "run_selectable", selectable)
    assert check_mutants.replay_faults(ROOT) == 1
    assert calls == [(ROOT, frozen, loaded)]


def test_build_shares_the_selectable_build_and_replays_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("SM_CACHE", raising=False)
    raw = (ROOT / MANIFEST).read_bytes()
    frozen = FrozenInputs(files=FrozenOrderedDict({ROOT / MANIFEST: raw}))
    made = Build(tree=ROOT, executable=ROOT / "replay", environment={})
    builds: list[Path] = []
    replays: list[int] = []

    def captured(_root: Path) -> FrozenInputs:
        return frozen

    def building[V](
        root: Path,
        *,
        inputs: FrozenInputs,
        loaded: Manifest,
        use: Callable[[SelectableTree], V],
    ) -> V:
        assert (inputs, loaded.faults) == (frozen, roster())
        builds.append(root)
        return use(SelectableTree(build=made, frozen=frozen))

    def replaying(
        build: Build,
        *,
        faults: Sequence[Fault],
        frozen: FrozenInputs,
        workers: int,
    ) -> FrozenList[str]:
        assert (build, faults, len(frozen.files)) == (made, roster(), 1)
        replays.append(workers)
        return FrozenList()

    monkeypatch.setattr(check_mutants, "capture", captured)
    monkeypatch.setattr(check_mutants, "selectable_build", building)
    monkeypatch.setattr(check_mutants, "replay_selectable", replaying)
    assert check_mutants.faults(("build",), root=ROOT) == 0
    assert (builds, replays) == ([ROOT], [])
    use_current_cache(tmp_path, monkeypatch)
    assert check_mutants.replay_faults(ROOT) == 0
    assert builds == [ROOT, ROOT]
    assert len(replays) == 1


def test_the_runner_supplies_replay_data_to_faults_but_not_to_its_build(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls: list[str] = []

    def replaying(root: Path) -> int:
        calls.append(f"replay {root == ROOT}")
        return 0

    def building(root: Path, *, inputs: FrozenInputs, loaded: Manifest) -> int:
        calls.append(
            f"build {root == ROOT} {len(inputs.files)} {loaded.faults == roster()}"
        )
        return 0

    def supplying(command: Callable[[], int]) -> int:
        calls.append("supplied")
        return command()

    def prepare(_root: Path) -> tuple[FrozenInputs, Manifest]:
        raw = (ROOT / MANIFEST).read_bytes()
        frozen = FrozenInputs(files=FrozenOrderedDict({ROOT / MANIFEST: raw}))
        return frozen, fault_manifest(raw.decode())

    monkeypatch.setattr(check_mutants, "replay_faults", replaying)
    monkeypatch.setattr(check_mutants, "build_selectable", building)
    monkeypatch.setattr(check_mutants, "supplied", supplying)
    monkeypatch.setattr(check_mutants, "prepared", prepare)
    assert run.dispatch(("faults", "build")) == 0
    built = "build True 1 True"
    assert calls == [built]
    assert run.dispatch(("faults",)) == 0
    assert calls == [built, "supplied", "replay True"]


def test_check_mutants_no_longer_builds_or_replays() -> None:
    for arguments in ((), ("selectable",), ("build",)):
        with pytest.raises(SystemExit):
            _ = check_mutants.run(arguments, root=ROOT)


def artifact(root: Path, executable: Path) -> Mapping[str, object]:
    return {
        "reason": "compiler-artifact",
        "package_id": f"path+{(root / 'crates/verify').as_uri()}#0.1.0",
        "profile": {"test": False},
        "target": {"name": "replay", "kind": ["bin"]},
        "executable": str(executable),
    }


def finishing(
    monkeypatch: pytest.MonkeyPatch, status: int, rows: Sequence[object]
) -> None:
    stdout = "\n".join(json.dumps(row) for row in rows).encode()

    def finished(command: Sequence[str], *, cwd: Path) -> process.Finished:
        assert cwd.is_dir()
        _, verb, *_ = command
        if verb == "metadata":
            package = cwd / "crates/verify"
            metadata = {
                "packages": [
                    {
                        "manifest_path": str(package / "Cargo.toml"),
                        "id": f"path+{package.as_uri()}#0.1.0",
                    }
                ]
            }
            return process.Finished(0, json.dumps(metadata).encode(), b"")
        return process.Finished(status, stdout, b"")

    monkeypatch.setattr(process, "run", finished)


def test_build_failure_cannot_execute_a_stale_artifact(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stale = tmp_path / "replay"
    _ = stale.write_bytes(b"stale executable")
    finishing(monkeypatch, 101, (artifact(tmp_path, stale),))
    with pytest.raises(process.CommandError):
        _ = build_executable(tmp_path, target=tmp_path / "build")


def test_cargo_reported_artifact_is_required_and_respects_its_location(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    executable = tmp_path / "custom-target" / "replay"
    executable.parent.mkdir()
    _ = executable.write_bytes(b"executable")
    built = artifact(tmp_path, executable)
    for rows in (
        (),
        (built, built),
        ({**built, "executable": str(tmp_path / "missing")},),
    ):
        finishing(monkeypatch, 0, rows)
        with pytest.raises(ArtifactSelectionError):
            _ = build_executable(tmp_path, target=tmp_path / "build")
    finishing(monkeypatch, 0, (built,))
    found = build_executable(tmp_path, target=tmp_path / "build")
    assert found == executable.resolve()


def test_a_failed_build_names_the_fault_each_error_is_in(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source = b"fn f() { match ::gamma_rt::active() { /* fault 1 */ 1 => { x }, /* original */ _ => { y } } }"
    write(tmp_path / "src/lib.rs", source.decode())
    error = {
        "reason": "compiler-message",
        "message": {
            "level": "error",
            "message": "cannot find value `x` in this scope",
            "spans": [
                {
                    "file_name": "src/lib.rs",
                    "byte_start": source.index(b"x"),
                    "line_start": 1,
                    "is_primary": True,
                }
            ],
        },
    }
    warning = {"reason": "compiler-message", "message": {"level": "warning"}}
    finishing(monkeypatch, 101, (warning, error))
    fault = Fault(
        name="sample",
        responsibility="audio",
        file="src/lib.rs",
        before="y",
        after="x",
        case="audio/case",
    )
    with pytest.raises(process.CommandError):
        _ = build_executable(
            tmp_path, target=tmp_path / "build", faults=(fault,)
        )
    named = "fault sample does not compile: cannot find value `x` in this scope"
    assert capsys.readouterr().err.splitlines() == [f"{named} (src/lib.rs:1)"]


def test_frozen_inputs_preserve_dirty_missing_and_untracked_file_states(
    tmp_path: Path,
) -> None:
    root = tmp_path / "repository"
    _ = process.checked(("git", "init", "-q", str(root)), cwd=tmp_path)
    tracked = root / "tracked.rs"
    absent = root / "absent.rs"
    _ = tracked.write_bytes(b"initial\n")
    _ = absent.write_bytes(b"initial\n")
    _ = process.checked(("git", "add", "tracked.rs", "absent.rs"), cwd=root)
    _ = tracked.write_bytes(b"dirty\r\n")
    absent.unlink()
    untracked = root / "config.toml"
    _ = untracked.write_bytes(b"input\n")
    inputs = capture(root)
    _ = inputs.check(root)
    for path, changed in (
        (tracked, b"initial\n"),
        (absent, b"appeared\n"),
        (untracked, b"changed\n"),
        (root / "new.rs", b"new\n"),
    ):
        original = path.read_bytes() if path.exists() else None
        _ = path.write_bytes(changed)
        with pytest.raises(ValueError, match="worktree inputs changed"):
            _ = inputs.check(root)
        if original is None:
            path.unlink()
        else:
            _ = path.write_bytes(original)
    untracked.unlink()
    with pytest.raises(ValueError, match="worktree inputs changed"):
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
        files={kept: b"kept\n", patched: b"fault 1\n", gone: b"gone\n"},
    )
    built = 1_000_000_000
    for path in scratch_files(tree):
        os.utime(path, ns=(built, built))
    sync_tree(root, tree=tree, files={kept: b"kept\n", patched: b"fault 2\n"})
    assert scratch_files(tree) == FrozenOrderedSet((
        tree / kept,
        tree / patched,
    ))
    assert not (tree / "crates/gone").exists()
    assert (tree / kept).stat().st_mtime_ns == built
    assert (tree / patched).stat().st_mtime_ns > built
    assert (tree / patched).read_bytes() == b"fault 2\n"


def replay(status: int, output: str, case: str = "audio/example") -> Replay:
    return replay_result(status, output=output, case=case, seconds=0.0)


def failures(
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    result: Replay,
    restored: Replay | None = None,
    baseline: Replay | None = None,
) -> FrozenList[str]:
    fault = Fault(
        name="zero",
        responsibility="audio",
        file="source.rs",
        before="before",
        after="after",
        case="audio/example",
    )
    healthy = replay(0, outcome("pass"))
    replays: Iterator[Replay] = iter((
        baseline or healthy,
        result,
        restored or healthy,
    ))

    def next_result(
        root: Path,
        *,
        case: str,
        executable: Path,
        environment: Mapping[str, str],
    ) -> Replay:
        assert (root, case, executable) == (
            tmp_path,
            fault.case,
            tmp_path / "replay",
        )
        assert "SM_CACHE" not in environment
        return next(replays)

    monkeypatch.setattr(check_mutants, "run_case", next_result)
    frozen = capture(tmp_path, listing=scratch_files)
    return replay_selectable(
        Build(tree=tmp_path, executable=tmp_path / "replay", environment={}),
        faults=(fault,),
        frozen=frozen,
        workers=1,
    )


def exercise(
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    result: Replay,
    restored: Replay | None = None,
) -> bool:
    return not failures(monkeypatch, tmp_path, result, restored)


def test_each_failure_is_named_by_its_fault_or_baseline_case(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    difference = replay(1, outcome("difference"))
    survived = replay(0, outcome("pass"))
    assert failures(monkeypatch, tmp_path, survived) == (
        "SURVIVED zero: audio/example status=pass exit=0",
    )
    assert failures(monkeypatch, tmp_path, difference, difference) == (
        "NOT RESTORED zero: audio/example",
    )
    assert failures(monkeypatch, tmp_path, difference, None, difference) == (
        "BASELINE FAILED audio/example",
    )


def test_a_failed_fault_run_ends_with_the_line_naming_its_failures(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    named = FrozenList(f"SURVIVED fault{index}: case" for index in range(7))
    loaded = Manifest(faults=FrozenList(), callers=FrozenOrderedDict())
    empty = FrozenInputs(files=FrozenOrderedDict())
    made = Build(tree=ROOT, executable=ROOT / "replay", environment={})

    def building[V](
        root: Path,
        *,
        inputs: FrozenInputs,
        loaded: Manifest,
        use: Callable[[SelectableTree], V],
    ) -> V:
        assert (root, inputs, loaded.faults) == (ROOT, empty, ())
        return use(SelectableTree(build=made, frozen=empty))

    def replaying(
        build: Build,
        *,
        faults: Sequence[Fault],
        frozen: FrozenInputs,
        workers: int,
    ) -> FrozenList[str]:
        assert (build, faults, frozen) == (made, (), empty)
        assert workers > 0
        return named

    monkeypatch.setattr(check_mutants, "selectable_build", building)
    monkeypatch.setattr(check_mutants, "replay_selectable", replaying)
    assert check_mutants.run_selectable(ROOT, inputs=empty, loaded=loaded) == 1
    *_, last = capsys.readouterr().out.splitlines()
    assert last == (
        "Failed 7: SURVIVED fault0: case; SURVIVED fault1: case; "
        "SURVIVED fault2: case; SURVIVED fault3: case; "
        "SURVIVED fault4: case; 2 more"
    )


def test_only_production_adapters_are_allowed() -> None:
    for name in (
        "crates/game/src/production.rs",
        "crates/game/src/production/movement.rs",
        PLAYED_RUNNER,
        "crates/verify/src/replay/played/platform.rs",
    ):
        assert source_path(name) == Ok(PurePosixPath(name))
    for name in (
        "crates/clean/types/src/lib.rs",
        "crates/game/src/tick.rs",
        "crates/verify/src/replay/hud.rs",
        "crates/game/src/production_other/audio.rs",
        "crates/game/src/production/../production.rs",
    ):
        assert "fault source" in refusal(source_path(name))


def test_any_reported_difference_data_failure_or_crash_kills(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    for result in (
        replay(1, "replay: " + outcome("difference")),
        replay(1, outcome("data-failure")),
        replay(1, outcome("checkpoint-failure")),
        replay(101, outcome("pass")),
        replay(-11, ""),
        replay(-6, ""),
    ):
        assert exercise(monkeypatch, tmp_path, result), result


def test_a_pass_an_unsupported_case_or_another_case_cannot_kill(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    for result in (
        replay(0, outcome("pass")),
        replay(1, outcome("unsupported")),
        replay(1, ""),
        replay(1, outcome("difference", case="another/case")),
        replay(-9, ""),
        replay(-9, outcome("difference")),
    ):
        assert not exercise(monkeypatch, tmp_path, result), result


def test_restored_baseline_must_pass(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    difference = replay(1, outcome("difference"))
    assert not exercise(monkeypatch, tmp_path, difference, difference)


def test_restored_pass_must_keep_receipt_identity(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    for before, after in (
        ("cuts = 3", "cuts = 4"),
        ("restorations = 2", "restorations = 1"),
        ('observation_sha256 = "original"', 'observation_sha256 = "changed"'),
    ):
        restored = replay(0, outcome("pass").replace(before, after))
        difference = replay(1, outcome("difference"))
        assert not exercise(monkeypatch, tmp_path, difference, restored), after


def test_supported_responsibilities_cannot_lose_faults() -> None:
    faults = roster()
    known = coverage_inputs(ROOT)
    assert validate_coverage(known, faults=faults) == Ok(None)
    for owner in FrozenOrderedSet(fault.responsibility for fault in faults):
        kept = FrozenList(
            fault for fault in faults if fault.responsibility != owner
        )
        assert "production fault" in refusal(
            validate_coverage(known, faults=kept)
        )
    first, *rest = faults
    for changed in (
        replace(first, responsibility="contact"),
        replace(first, case="blocks/missing-requests"),
        replace(first, rule="samus-movement/DoesNotExist"),
        replace(first, rule="shared-random/AdvanceRandom"),
    ):
        assert "fault" in refusal(
            validate_coverage(known, faults=(changed, *rest))
        )


def test_every_case_rule_is_a_catalogue_entry() -> None:
    faults = roster()
    known = coverage_inputs(ROOT)
    declared = FrozenOrderedSet(
        rule for case in known.cases.values() for rule in case.rules
    )
    missing = min(declared - FrozenOrderedSet(fault.rule for fault in faults))
    published = FrozenList(rule for rule in known.rules if rule != missing)
    assert re.search(
        rf"names unknown catalogue rule {re.escape(missing)}$",
        refusal(
            validate_coverage(replace(known, rules=published), faults=faults)
        ),
    )


def test_every_anchor_names_one_place_in_its_source() -> None:
    for fault in roster():
        source = (ROOT / fault.file).read_bytes()
        assert source_path(fault.file) == Ok(PurePosixPath(fault.file))
        assert source.count(fault.before.encode()) == 1, fault.name


def fabricated_repository(root: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    fabricate_coverage(monkeypatch)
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
            'case = "played row-1 0 9"',
            "",
        )),
    )
    write(root / PLAYED_RUNNER, "let held = pad;\n")


def fabricate_coverage(monkeypatch: pytest.MonkeyPatch) -> None:
    def known(_root: Path) -> Coverage:
        return Coverage(
            cases=FrozenOrderedDict({
                "audio/example": ReplayCase(
                    responsibilities=FrozenList(("audio",)), rules=FrozenList()
                )
            }),
            supported=FrozenOrderedSet(("audio/example",)),
            rules=FrozenList(),
        )

    monkeypatch.setattr(check_mutants, "coverage_inputs", known)


def test_manifest_validation_checks_anchors_without_building(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def never_built(root: Path, *, target: Path) -> Path:
        raise AssertionError((root, target))

    monkeypatch.setattr(check_mutants, "build_executable", never_built)
    fabricated_repository(tmp_path, monkeypatch)
    source = tmp_path / "crates/game/src/production.rs"
    for text, unique in (
        ("let elapsed = measured;\n", True),
        ("let elapsed = sampled;\n", False),
        ("let a = measured;\nlet b = measured;\n", False),
    ):
        write(source, text)
        if unique:
            assert check_mutants.run(("validate",), root=tmp_path) == 0
        else:
            with pytest.raises(ValueError, match="one unique changed fragment"):
                _ = check_mutants.run(("validate",), root=tmp_path)


def test_a_source_that_resolves_outside_its_owners_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fabricated_repository(tmp_path, monkeypatch)
    outside = tmp_path / "crates/other/src/lib.rs"
    write(outside, "let elapsed = measured;\n")
    adapter = tmp_path / "crates/game/src/production.rs"
    adapter.parent.mkdir(parents=True)
    adapter.symlink_to(outside)
    with pytest.raises(ValueError, match="outside game's production"):
        _ = check_mutants.run(("validate",), root=tmp_path)
    adapter.unlink()
    write(adapter, "let elapsed = measured;\n")
    owned = tmp_path / "crates/game/src/production/owned.rs"
    write(
        tmp_path / MANIFEST,
        (tmp_path / MANIFEST).read_text()
        + '[runtime_callers]\n"crates/game/src/production/owned.rs" = ["f"]\n',
    )
    owned.parent.mkdir(parents=True, exist_ok=True)
    owned.symlink_to(outside)
    with pytest.raises(ValueError, match="outside game's production"):
        _ = check_mutants.run(("validate",), root=tmp_path)


def test_a_fault_in_the_exact_encoder_is_owned(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fabricated_repository(tmp_path, monkeypatch)
    manifest = tmp_path / MANIFEST
    write(
        manifest,
        manifest.read_text().replace(
            'file = "crates/game/src/production.rs"',
            'file = "crates/game/src/exact/light.rs"',
        ),
    )
    write(tmp_path / "crates/game/src/exact/light.rs", "let lit = measured;\n")
    assert check_mutants.run(("validate",), root=tmp_path) == 0


def test_a_fault_in_the_content_loader_is_owned(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fabricated_repository(tmp_path, monkeypatch)
    manifest = tmp_path / MANIFEST
    write(
        manifest,
        manifest.read_text().replace(
            'file = "crates/game/src/production.rs"',
            'file = "crates/game/src/content/loader.rs"',
        ),
    )
    write(
        tmp_path / "crates/game/src/content/loader.rs", "let set = measured;\n"
    )
    assert check_mutants.run(("validate",), root=tmp_path) == 0


def test_a_baseline_case_without_an_expected_outcome_stops_validation(
    tmp_path: Path,
) -> None:
    baseline = tmp_path / "baseline.toml"
    committed = ROOT / "scenarios/replay/baseline.toml"
    write(baseline, committed.read_text() + '[[case]]\nid = "audio/other"\n')
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.baseline(baseline)


def played_report(stop: str, row: str = "row-1") -> str:
    return f'PLAYED_ALONE row={row} start=0 held=4 stop={stop} seed_held=["energy"]\n'


def test_a_played_run_kills_on_any_difference_or_data_failure() -> None:
    case = "played row-1 0 9"
    stopped = played_report('At(Difference { cut: 5, field: "camera.x" })')
    ended = receipt(played_report("End"), case=case)
    assert ended is not None
    assert ended.passed
    assert receipt(stopped, case=case) == receipt_of(
        {
            "id": case,
            "report": stopped.strip(),
            "outcome": {"status": "difference"},
        },
        status="difference",
    )
    for output in (
        played_report("End", row="row-2"),
        played_report("End") * 2,
        "",
    ):
        assert receipt(output, case=case) is None
    fault = Fault(
        name="stale",
        responsibility="played",
        file=PLAYED_RUNNER,
        before="controller.held",
        after="stale.held",
        case=case,
    )

    def played(status: int, output: str) -> Replay:
        return replay(status, output, case)

    for result, killed in (
        (played(0, stopped), True),
        (
            played(
                1, 'replay: played: DataFailure { cut: None, source: "pad" }'
            ),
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
        file=PLAYED_RUNNER,
        before="controller.held",
        after="stale.held",
        case="played row-1 0 9",
    )
    startup = 'replay: played: Unsupported { cut: None, dependency: "pad" }'
    found = detected(
        fault, replay=replay(1, startup, fault.case), crashes=CRASHES
    )
    assert found.value is None
    first_line, *_ = found.lines
    assert first_line.startswith("INVALID stale: "), found.lines
