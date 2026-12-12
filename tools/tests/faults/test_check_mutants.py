from collections.abc import Mapping
from dataclasses import replace
from functools import partial
from json import dumps
from os import utime
from pathlib import Path, PurePosixPath
from re import escape
from sys import executable
from typing import Final, final
lazy from collections.abc import Callable, Iterator, Sequence

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.core.replay_data import INSTALLED, PINS, stamp
from sm_tools.core.engine_runner import ArtifactSelectionError
from sm_tools.faults.core.check_mutants import (
    BASELINE,
    DOMAINS,
    INDEX,
    MANIFEST,
    PLAYED_RUNNER,
    Fault,
    Manifest,
    Receipt,
    Replay,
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
    build_executable,
    capture,
    catalogue_specs,
    coverage_inputs,
    fault_manifest,
    receipt,
    replay_result,
    replay_selectable,
    scratch_files,
    sync_tree,
)
from sm_tools.shell import process, repository_data, run
from sm_tools.shell.checkout import ROOT
from tests.faults.outcomes import Log, outcome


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
    assert found == ("world-blocks/Closure", "world-blocks/Untested")
    with (specs / "world-blocks.md").open("a", encoding="utf-8") as spec:
        _ = spec.write("### Untested\n")
    with pytest.raises(ValueError, match="duplicate catalogue entry"):
        _ = catalogue_rules(catalogue_specs(tmp_path))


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
        "contact",
        "played",
        PLAYED_RUNNER,
        "old",
        "new",
        "played steam 0 200",
        "PuffTouches",
    )
    placement = replace(fault, name="placement", rule="VentPlaced")
    unassigned = replace(fault, name="unassigned", rule=None)

    def report(logs: Sequence[str]) -> FrozenList[str]:
        return rule_coverage(
            ("PuffTouches", "PuffReach", "VentPlaced"),
            (fault, placement, unassigned),
            logs,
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
    for label, lines in FrozenOrderedDict({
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
    }).items():
        assert report(("\n".join(lines),)) == expected, label
    assert report(("\n".join(contact[:-1]), contact_pass)) == expected
    assert report(("\n".join((*contact, *kill_block(unassigned))),)) == (
        "PuffTouches: killed through contact",
        *expected[1:],
    )


def current_cache(tmp_path: Path) -> FrozenOrderedDict[str, str]:
    write(tmp_path / INSTALLED, stamp(PINS))
    return FrozenOrderedDict({"SM_CACHE": str(tmp_path / "cache")})


@pytest.mark.parametrize(
    ("cached", "stamped", "status"),
    FrozenList((
        (False, None, 2),
        (True, None, 3),
        (True, "asset_sha256 = 'old'\n", 3),
    )),
)
def test_selectable_refuses_missing_or_stale_cache_before_loading_manifest(
    tmp_path: Path, *, cached: bool, stamped: str | None, status: int
) -> None:
    environment = (
        FrozenOrderedDict({"SM_CACHE": "cache"})
        if cached
        else FrozenOrderedDict[str, str]()
    )
    if stamped is not None:
        write(tmp_path / INSTALLED, stamped)
    assert (
        check_mutants.replay_faults(tmp_path, environment=environment) == status
    )


def test_run_faults_uses_the_selectable_runner(tmp_path: Path) -> None:
    raw = (ROOT / MANIFEST).read_bytes()
    loaded = fault_manifest(raw.decode())
    chosen_status = 17

    def selectable(root: Path, inputs: FrozenInputs, chosen: Manifest) -> int:
        assert (root, inputs.files.get(ROOT / MANIFEST), chosen) == (
            ROOT,
            raw,
            loaded,
        )
        return chosen_status

    assert (
        check_mutants.replay_faults(
            ROOT, environment=current_cache(tmp_path), select=selectable
        )
        == chosen_status
    )


@final
class SharedBuild:
    def __init__(self, made: Build, frozen: FrozenInputs) -> None:
        self.made: Final = made
        self.frozen: Final = frozen
        self.builds: Final[Log[Path]] = Log()
        self.replays: Final[Log[int]] = Log()

    def captured(self, _root: Path) -> FrozenInputs:
        return self.frozen

    def building[V](
        self,
        root: Path,
        _inputs: FrozenInputs,
        _loaded: Manifest,
        use: Callable[[Build, FrozenInputs], V],
    ) -> V:
        self.builds.add(root)
        return use(self.made, self.frozen)

    def replaying(
        self,
        build: Build,
        _faults: Sequence[Fault],
        _frozen: FrozenInputs,
        workers: int,
    ) -> FrozenList[str]:
        assert build == self.made
        self.replays.add(workers)
        return FrozenList()


def test_build_shares_the_selectable_build_and_replays_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    raw = (ROOT / MANIFEST).read_bytes()
    shared = SharedBuild(
        Build(ROOT, ROOT / "replay", FrozenOrderedDict()),
        FrozenInputs(FrozenOrderedDict({ROOT / MANIFEST: raw})),
    )
    monkeypatch.setattr(check_mutants, "capture", shared.captured)
    monkeypatch.setattr(check_mutants, "selectable_build", shared.building)
    monkeypatch.setattr(check_mutants, "replay_selectable", shared.replaying)
    assert check_mutants.faults(("build",), ROOT) == 0
    assert (shared.builds.entries, shared.replays.entries) == ((ROOT,), ())
    environment = current_cache(tmp_path)
    select = partial(check_mutants.run_selectable, builder=shared.building)
    assert (
        check_mutants.replay_faults(
            ROOT, environment=environment, select=select
        )
        == 0
    )
    assert shared.builds.entries == (ROOT, ROOT)
    assert len(shared.replays.entries) == 1


def test_the_runner_supplies_replay_data_to_faults_but_not_to_its_build(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls = Log[str]()

    def replaying(root: Path) -> int:
        calls.add(f"replay {root == ROOT}")
        return 0

    def building(root: Path, _inputs: FrozenInputs, _loaded: Manifest) -> int:
        calls.add(f"build {root == ROOT}")
        return 0

    def supplying(command: Callable[[], int]) -> int:
        calls.add("supplied")
        return command()

    def prepare(_root: Path) -> tuple[FrozenInputs, Manifest]:
        raw = (ROOT / MANIFEST).read_bytes()
        frozen = FrozenInputs(FrozenOrderedDict({ROOT / MANIFEST: raw}))
        return frozen, fault_manifest(raw.decode())

    monkeypatch.setattr(check_mutants, "replay_faults", replaying)
    monkeypatch.setattr(check_mutants, "build_selectable", building)
    monkeypatch.setattr(check_mutants, "supplied", supplying)
    monkeypatch.setattr(check_mutants, "prepared", prepare)
    assert run.dispatch(("faults", "build")) == 0
    assert calls.entries == ("build True",)
    assert run.dispatch(("faults",)) == 0
    assert calls.entries == ("build True", "supplied", "replay True")


def test_check_mutants_no_longer_builds_or_replays() -> None:
    for arguments in ((), ("selectable",), ("build",)):
        with pytest.raises(SystemExit):
            _ = check_mutants.run(arguments, ROOT)


def artifact(root: Path, built: Path) -> FrozenOrderedDict[str, object]:
    return FrozenOrderedDict({
        "reason": "compiler-artifact",
        "package_id": f"path+{(root / 'crates/verify').as_uri()}#0.1.0",
        "profile": FrozenOrderedDict({"test": False}),
        "target": FrozenOrderedDict({
            "name": "replay",
            "kind": FrozenList(("bin",)),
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
    root: Path, status: int, rows: Sequence[object]
) -> FrozenOrderedDict[str, str]:
    package = root / "crates/verify"
    metadata = FrozenOrderedDict({
        "packages": FrozenList((
            FrozenOrderedDict({
                "manifest_path": str(package / "Cargo.toml"),
                "id": f"path+{package.as_uri()}#0.1.0",
            }),
        ))
    })
    outputs = FrozenOrderedDict({
        "metadata": (0, dumps(metadata, default=dict)),
        "build": (status, "\n".join(dumps(row, default=dict) for row in rows)),
    })
    cargo = root / "bin/cargo"
    write(cargo, f"#!{executable}\n{FAKE_CARGO}")
    cargo.chmod(0o755)
    write(cargo.with_name("cargo.json"), dumps(outputs, default=dict))
    return FrozenOrderedDict({"CARGO": str(cargo)})


def test_build_failure_cannot_execute_a_stale_artifact(tmp_path: Path) -> None:
    stale = tmp_path / "replay"
    _ = stale.write_bytes(b"stale executable")
    environment = finishing(tmp_path, 101, (artifact(tmp_path, stale),))
    with pytest.raises(process.CommandError):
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
            FrozenOrderedDict({
                **built,
                "executable": str(tmp_path / "missing"),
            }),
        ),
    ):
        refused = finishing(tmp_path, 0, rows)
        with pytest.raises(ArtifactSelectionError):
            _ = build_executable(
                tmp_path, target=tmp_path / "build", environment=refused
            )
    environment = finishing(tmp_path, 0, (built,))
    found = build_executable(
        tmp_path, target=tmp_path / "build", environment=environment
    )
    assert found == replay_binary.resolve()


def test_a_failed_build_names_the_fault_each_error_is_in(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source = b"fn f() { match ::gamma_rt::active() { /* fault 1 */ 1 => { x }, /* original */ _ => { y } } }"
    write(tmp_path / "src/lib.rs", source.decode())
    error = FrozenOrderedDict({
        "reason": "compiler-message",
        "message": FrozenOrderedDict({
            "level": "error",
            "message": "cannot find value `x` in this scope",
            "spans": FrozenList((
                FrozenOrderedDict({
                    "file_name": "src/lib.rs",
                    "byte_start": source.index(b"x"),
                    "line_start": 1,
                    "is_primary": True,
                }),
            )),
        }),
    })
    warning = FrozenOrderedDict({
        "reason": "compiler-message",
        "message": FrozenOrderedDict({"level": "warning"}),
    })
    environment = finishing(tmp_path, 101, (warning, error))
    fault = Fault("sample", "audio", "src/lib.rs", "y", "x", "audio/case")
    with pytest.raises(process.CommandError):
        _ = build_executable(
            tmp_path,
            target=tmp_path / "build",
            faults=(fault,),
            environment=environment,
        )
    named = "fault sample does not compile: cannot find value `x` in this scope"
    assert capsys.readouterr().err.splitlines() == [f"{named} (src/lib.rs:1)"]


def dirty_repository(tmp_path: Path) -> Path:
    root = tmp_path / "repository"
    _ = process.checked(("git", "init", "-q", str(root)), cwd=tmp_path)
    tracked = root / "tracked.rs"
    absent = root / "absent.rs"
    _ = tracked.write_bytes(b"initial\n")
    _ = absent.write_bytes(b"initial\n")
    _ = process.checked(("git", "add", "tracked.rs", "absent.rs"), cwd=root)
    _ = tracked.write_bytes(b"dirty\r\n")
    absent.unlink()
    _ = (root / "config.toml").write_bytes(b"input\n")
    return root


def refuses_then_restores(
    inputs: FrozenInputs, root: Path, path: Path, changed: bytes
) -> None:
    original = path.read_bytes() if path.exists() else None
    _ = path.write_bytes(changed)
    with pytest.raises(ValueError, match="worktree inputs changed"):
        _ = inputs.check(root)
    if original is None:
        path.unlink()
    else:
        _ = path.write_bytes(original)


def test_frozen_inputs_preserve_dirty_missing_and_untracked_file_states(
    tmp_path: Path,
) -> None:
    root = dirty_repository(tmp_path)
    untracked = root / "config.toml"
    inputs = capture(root)
    _ = inputs.check(root)
    for path, changed in (
        (root / "tracked.rs", b"initial\n"),
        (root / "absent.rs", b"appeared\n"),
        (untracked, b"changed\n"),
        (root / "new.rs", b"new\n"),
    ):
        refuses_then_restores(inputs, root, path, changed)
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
        tree,
        FrozenOrderedDict({
            kept: b"kept\n",
            patched: b"fault 1\n",
            gone: b"gone\n",
        }),
    )
    built = 1_000_000_000
    for path in scratch_files(tree):
        utime(path, ns=(built, built))
    sync_tree(
        root, tree, FrozenOrderedDict({kept: b"kept\n", patched: b"fault 2\n"})
    )
    assert scratch_files(tree) == FrozenOrderedSet((
        tree / kept,
        tree / patched,
    ))
    assert not (tree / "crates/gone").exists()
    assert (tree / kept).stat().st_mtime_ns == built
    assert (tree / patched).stat().st_mtime_ns > built
    assert (tree / patched).read_bytes() == b"fault 2\n"


def replay(status: int, output: str, case: str = "audio/example") -> Replay:
    return replay_result(status, output, case, 0.0)


def failures(
    tmp_path: Path,
    result: Replay,
    restored: Replay | None = None,
    baseline: Replay | None = None,
) -> FrozenList[str]:
    fault = Fault(
        "zero", "audio", "source.rs", "before", "after", "audio/example"
    )
    healthy = replay(0, outcome("pass"))
    replays: Iterator[Replay] = iter((
        baseline or healthy,
        result,
        restored or healthy,
    ))

    def next_result(
        _root: Path, _case: str, _executable: Path, _env: Mapping[str, str]
    ) -> Replay:
        return next(replays)

    frozen = capture(tmp_path, scratch_files)
    return replay_selectable(
        Build(
            tmp_path,
            tmp_path / "replay",
            FrozenOrderedDict(),
            replay_case=next_result,
        ),
        (fault,),
        frozen,
        1,
    )


def exercise(
    tmp_path: Path, result: Replay, restored: Replay | None = None
) -> bool:
    return not failures(tmp_path, result, restored)


def test_each_failure_is_named_by_its_fault_or_baseline_case(
    tmp_path: Path,
) -> None:
    difference = replay(1, outcome("difference"))
    survived = replay(0, outcome("pass"))
    assert failures(tmp_path, survived) == (
        "SURVIVED zero: audio/example status=pass exit=0",
    )
    assert failures(tmp_path, difference, difference) == (
        "NOT RESTORED zero: audio/example",
    )
    assert failures(tmp_path, difference, None, difference) == (
        "BASELINE FAILED audio/example",
    )


def test_a_failed_fault_run_ends_with_the_line_naming_its_failures(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    loaded = Manifest(
        FrozenList(
            Fault(f"fault{index}", "audio", "source.rs", "old", "new", "case")
            for index in range(7)
        ),
        FrozenOrderedDict(),
    )

    def survived(
        _root: Path, case: str, _executable: Path, _env: Mapping[str, str]
    ) -> Replay:
        return replay(0, outcome("pass", case), case)

    def building(
        _root: Path,
        _inputs: FrozenInputs,
        _loaded: Manifest,
        use: Callable[[Build, FrozenInputs], FrozenList[str]],
    ) -> FrozenList[str]:
        build = Build(
            tmp_path,
            tmp_path / "replay",
            FrozenOrderedDict(),
            replay_case=survived,
        )
        return use(build, capture(tmp_path, scratch_files))

    assert (
        check_mutants.run_selectable(
            ROOT, FrozenInputs(FrozenOrderedDict()), loaded, builder=building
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
        PLAYED_RUNNER,
        "crates/verify/src/replay/played/platform.rs",
    ):
        assert source_path(name) == PurePosixPath(name)
    for refused in (
        "crates/clean/types/src/lib.rs",
        "crates/game/src/tick.rs",
        "crates/verify/src/replay/hud.rs",
        "crates/game/src/production_other/audio.rs",
        "crates/game/src/production/../production.rs",
    ):
        with pytest.raises(ValueError, match="fault source"):
            _ = source_path(refused)


def test_any_reported_difference_data_failure_or_crash_kills(
    tmp_path: Path,
) -> None:
    for result in (
        replay(1, "replay: " + outcome("difference")),
        replay(1, outcome("data-failure")),
        replay(1, outcome("checkpoint-failure")),
        replay(101, outcome("pass")),
        replay(-11, ""),
        replay(-6, ""),
    ):
        assert exercise(tmp_path, result), result


def test_a_pass_an_unsupported_case_or_another_case_cannot_kill(
    tmp_path: Path,
) -> None:
    for result in (
        replay(0, outcome("pass")),
        replay(1, outcome("unsupported")),
        replay(1, ""),
        replay(1, outcome("difference", case="another/case")),
        replay(-9, ""),
        replay(-9, outcome("difference")),
    ):
        assert not exercise(tmp_path, result), result


def test_restored_baseline_must_pass(tmp_path: Path) -> None:
    difference = replay(1, outcome("difference"))
    assert not exercise(tmp_path, difference, difference)


def test_restored_pass_must_keep_receipt_identity(tmp_path: Path) -> None:
    for before, after in (
        ("cuts = 3", "cuts = 4"),
        ("restorations = 2", "restorations = 1"),
        ('observation_sha256 = "original"', 'observation_sha256 = "changed"'),
    ):
        restored = replay(0, outcome("pass").replace(before, after))
        difference = replay(1, outcome("difference"))
        assert not exercise(tmp_path, difference, restored), after


def test_supported_responsibilities_cannot_lose_faults() -> None:
    faults = roster()
    known = coverage_inputs(ROOT)
    validate_coverage(known, faults)
    for owner in FrozenOrderedSet(fault.responsibility for fault in faults):
        kept = FrozenList(
            fault for fault in faults if fault.responsibility != owner
        )
        with pytest.raises(ValueError, match="production fault"):
            validate_coverage(known, kept)
    first, *rest = faults
    for changed in (
        replace(first, responsibility="contact"),
        replace(first, case="blocks/missing-requests"),
        replace(first, rule="samus-movement/DoesNotExist"),
        replace(first, rule="shared-random/AdvanceRandom"),
    ):
        with pytest.raises(ValueError, match="fault"):
            validate_coverage(known, (changed, *rest))


def test_every_case_rule_is_a_catalogue_entry() -> None:
    faults = roster()
    known = coverage_inputs(ROOT)
    declared = FrozenOrderedSet(
        rule for case in known.cases.values() for rule in case.rules
    )
    missing = min(declared - FrozenOrderedSet(fault.rule for fault in faults))
    published = FrozenList(rule for rule in known.rules if rule != missing)
    with pytest.raises(
        ValueError, match=rf"names unknown catalogue rule {escape(missing)}$"
    ):
        validate_coverage(replace(known, rules=published), faults)


def test_every_anchor_names_one_place_in_its_source() -> None:
    for fault in roster():
        source = (ROOT / source_path(fault.file)).read_bytes()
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
            'case = "played row-1 0 9"',
            "",
        )),
    )
    write(root / PLAYED_RUNNER, "let held = pad;\n")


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
        ("let elapsed = measured;\n", True),
        ("let elapsed = sampled;\n", False),
        ("let a = measured;\nlet b = measured;\n", False),
    ):
        write(source, text)
        if unique:
            assert check_mutants.run(("validate",), tmp_path) == 0
        else:
            with pytest.raises(ValueError, match="one unique changed fragment"):
                _ = check_mutants.run(("validate",), tmp_path)


def test_a_source_that_resolves_outside_its_owners_is_refused(
    tmp_path: Path,
) -> None:
    fabricated_repository(tmp_path)
    outside = tmp_path / "crates/other/src/lib.rs"
    write(outside, "let elapsed = measured;\n")
    adapter = tmp_path / "crates/game/src/production.rs"
    adapter.parent.mkdir(parents=True)
    adapter.symlink_to(outside)
    with pytest.raises(ValueError, match="outside game's production"):
        _ = check_mutants.run(("validate",), tmp_path)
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
        _ = check_mutants.run(("validate",), tmp_path)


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
    write(tmp_path / "crates/game/src/exact/light.rs", "let lit = measured;\n")
    assert check_mutants.run(("validate",), tmp_path) == 0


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
        tmp_path / "crates/game/src/content/loader.rs", "let set = measured;\n"
    )
    assert check_mutants.run(("validate",), tmp_path) == 0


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
    ended = receipt(played_report("End"), case)
    assert ended is not None
    assert ended.passed
    observed = FrozenOrderedDict({
        "id": case,
        "report": stopped.strip(),
        "outcome": FrozenOrderedDict({"status": "difference"}),
    })
    canonical = dumps(
        observed, default=dict, sort_keys=True, separators=(",", ":")
    )
    assert receipt(stopped, case) == Receipt(
        canonical=canonical, status="difference", passed=False
    )
    for output in (
        played_report("End", row="row-2"),
        played_report("End") * 2,
        "",
    ):
        assert receipt(output, case) is None
    fault = Fault(
        "stale", "played", PLAYED_RUNNER, "controller.held", "stale.held", case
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
        found = detected(fault, result, CRASHES).value is not None
        assert found == killed, result


def test_a_played_startup_result_other_than_a_data_failure_is_invalid() -> None:
    fault = Fault(
        "stale",
        "played",
        PLAYED_RUNNER,
        "controller.held",
        "stale.held",
        "played row-1 0 9",
    )
    startup = 'replay: played: Unsupported { cut: None, dependency: "pad" }'
    found = detected(fault, replay(1, startup, fault.case), CRASHES)
    assert found.value is None
    first_line, *_ = found.lines
    assert first_line.startswith("INVALID stale: "), found.lines
