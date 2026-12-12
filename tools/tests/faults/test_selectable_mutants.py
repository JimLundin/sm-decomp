import re
from concurrent.futures import Future
from itertools import count
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList
from std.result import Result

from sm_tools.core.engine_runner import BuildError
from sm_tools.faults.core.check_mutants import (
    Fault,
    Replay,
    crash_receipt,
    require_unique_anchor,
    rule_coverage,
)
from sm_tools.faults.core.selectable_faults import (
    Replacement,
    instrument_file,
    named_error,
)
from sm_tools.faults.shell import check_mutants
from sm_tools.faults.shell.check_mutants import (
    Build,
    capture,
    receipt,
    replay_result,
    replay_selectable,
    scratch_files,
)
from sm_tools.repository.core.rust import parse
from sm_tools.shell import process
from tests.faults.outcomes import accepted, outcome, refusal

CASE = "audio/example"


def replayed(status: int, output: str, seconds: float = 0.0) -> Replay:
    return replay_result(status, output=output, case=CASE, seconds=seconds)


def change(source: bytes, ordinal: int, before: str, after: str) -> Replacement:
    fault = Fault(
        name=str(ordinal),
        responsibility="test",
        file="test.rs",
        before=before,
        after=after,
        case="case",
    )
    return Replacement(
        ordinal=ordinal,
        start=accepted(require_unique_anchor(fault, source=source)),
        before=before.encode(),
        after=after.encode(),
    )


def instrument(
    source: bytes, variants: Sequence[Replacement], callers: Sequence[str]
) -> Result[bytes, ValueError]:
    return instrument_file(
        source, syntax=parse(source), replacements=variants, callers=callers
    )


def test_overlapping_anchors_keep_independent_literal_bodies(
    tmp_path: Path,
) -> None:
    source = b"""
extern crate self as gamma_rt;
pub fn active() -> u32 { std::env::args().nth(1).unwrap().parse().unwrap() }
const fn inner(x: u8) -> u8 { let value = x + 1; value * 2 }
const fn outer(x: u8) -> u8 { inner(x) }
fn main() { println!("{}", outer(3)); }
"""
    variants = (
        change(
            source,
            1,
            "let value = x + 1;",
            "let next = x * 3; let value = next + 1;",
        ),
        change(source, 2, "x + 1", "x - 1"),
        change(source, 3, "x + 1", "x + 10"),
    )
    generated = accepted(instrument(source, variants, ("outer",)))
    executable = tmp_path / "switch"
    _ = process.checked(
        ("rustc", "--edition=2024", "-", "-o", str(executable)),
        cwd=tmp_path,
        stdin=generated,
    )
    scores = FrozenList(
        process
        .checked((str(executable), str(ordinal)), cwd=tmp_path)
        .decode()
        .strip()
        for ordinal in (0, 1, 2, 3, 0)
    )
    assert scores == ("8", "20", "4", "26", "8")


def test_refuses_edits_outside_a_body_and_overlapping_nested_functions() -> (
    None
):
    source = b"const N: u8 = 7; fn run() -> u8 { const fn inner() -> u8 { 2 } inner() + 3 }"
    for variants, callers, refused in (
        (
            (change(source, 1, "N: u8 = 7", "N: u8 = 9"),),
            (),
            "must change a Rust function body",
        ),
        (
            (change(source, 1, "inner() + 3", "inner() - 3"),),
            ("inner",),
            "overlapping Rust function bodies",
        ),
        ((), ("missing",), r"missing const caller\(s\): \['missing'\]"),
    ):
        assert re.search(
            refused, refusal(instrument(source, variants, callers))
        )
    nested = accepted(
        instrument(source, (change(source, 1, "{ 2 }", "{ 4 }"),), ())
    )
    guarded = (
        b"fn inner() -> u8 { match ::gamma_rt::active() {"
        b" /* fault 1 */ 1 => { 4 }, /* original */ _ => { 2 } } }"
    )
    assert nested == source.replace(
        b"const fn inner() -> u8 { 2 }", b" " + guarded
    )


def launches_until_refused(
    tree: Path, monkeypatch: pytest.MonkeyPatch, edit_at: int, phase: str
) -> int:
    fault = Fault(
        name="sample",
        responsibility="audio",
        file="source.rs",
        before="old",
        after="new",
        case=CASE,
    )
    tree.mkdir()
    scenario = tree / "scenario.toml"
    _ = scenario.write_text("original")
    frozen = capture(tree, listing=scratch_files)
    launches = count(1)

    def replay(
        root: Path,
        *,
        case: str,
        executable: Path,
        environment: Mapping[str, str],
    ) -> Replay:
        assert (root, case, executable) == (tree, CASE, tree / "tools")
        if next(launches) == edit_at:
            _ = scenario.write_text("changed")
        if environment.get("GAMMA_ACTIVE"):
            return replayed(1, outcome("difference"))
        return replayed(0, outcome("pass"))

    monkeypatch.setattr(check_mutants, "run_case", replay)
    with pytest.raises(ValueError, match=f"^{phase}: worktree inputs changed"):
        _ = replay_selectable(
            Build(tree=tree, executable=tree / "tools", environment={}),
            faults=(fault,),
            frozen=frozen,
            workers=1,
        )
    return next(launches) - 1


def test_worker_validates_the_private_inputs_used_for_replay(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for edit_at, phase, launched in (
        (1, "baseline phase", 1),
        (2, "fault phase", 3),
        (3, "fault phase", 3),
    ):
        tree = tmp_path / str(edit_at)
        assert (
            launches_until_refused(tree, monkeypatch, edit_at, phase)
            == launched
        )


def test_shared_executable_restores_in_a_fresh_process_and_credits_each_rule(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    faults = FrozenList(
        Fault(
            name=name,
            responsibility="audio",
            file="source.rs",
            before="old",
            after="new",
            case=CASE,
            rule=name,
        )
        for name in ("first", "second")
    )
    requests: list[tuple[Path, str | None]] = []

    def replay(
        root: Path,
        *,
        case: str,
        executable: Path,
        environment: Mapping[str, str],
    ) -> Replay:
        assert (root, case) == (tmp_path, CASE)
        selected = environment.get("GAMMA_ACTIVE")
        requests.append((executable, selected))
        if selected:
            return replayed(1, outcome("difference"), 0.1)
        return replayed(0, outcome("pass"), 0.1)

    monkeypatch.setattr(check_mutants, "run_case", replay)
    executable = tmp_path / "immutable"
    frozen = capture(tmp_path, listing=scratch_files)
    assert not replay_selectable(
        Build(tree=tmp_path, executable=executable, environment={}),
        faults=faults,
        frozen=frozen,
        workers=1,
    )
    assert requests == [
        (executable, ordinal) for ordinal in (None, "1", None, "2", None)
    ]
    log = capsys.readouterr().out
    assert rule_coverage(("first", "second"), faults=faults, logs=(log,)) == (
        "first: killed through first",
        "second: killed through second",
        "Unassigned faults: 0",
    )


def started(ordinal: str | None) -> str:
    seconds = float(ordinal or 0)
    return f"TIMING replay case={CASE} seconds={seconds:.6f}"


def test_parallel_faults_report_each_verdict_whole_in_manifest_order(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    results = {
        "1": replayed(1, outcome("difference")),
        "2": replayed(0, outcome("pass")),
        "3": replayed(1, outcome("unsupported")),
        "4": replayed(-11, ""),
    }
    faults = FrozenList(
        Fault(
            name=name,
            responsibility="audio",
            file="source.rs",
            before="old",
            after="new",
            case=CASE,
        )
        for name in ("kill", "survivor", "invalid", "crash")
    )
    last_fault_ran: Future[bool] = Future()
    waited: list[bool] = []

    def replay(
        root: Path,
        *,
        case: str,
        executable: Path,
        environment: Mapping[str, str],
    ) -> Replay:
        assert (root, case, executable) == (tmp_path, CASE, tmp_path / "tools")
        selected = environment.get("GAMMA_ACTIVE")
        if selected == "1":
            waited.append(last_fault_ran.result(timeout=30))
        if selected == "4":
            _ = last_fault_ran.set_result(True)
        found = results.get(selected or "", replayed(0, outcome("pass")))
        return Replay(
            status=found.status,
            receipt=found.receipt,
            seconds=float(selected or 0),
        )

    monkeypatch.setattr(check_mutants, "run_case", replay)
    frozen = capture(tmp_path, listing=scratch_files)
    assert replay_selectable(
        Build(tree=tmp_path, executable=tmp_path / "tools", environment={}),
        faults=faults,
        frozen=frozen,
        workers=4,
    ) == (
        f"SURVIVED survivor: {CASE} status=pass exit=0",
        f"INVALID invalid: {CASE} status=unsupported exit=1",
    )
    assert waited == [True]
    lines = FrozenList(
        line
        for line in capsys.readouterr().out.splitlines()
        if not line.startswith("TIMING input-check ")
    )
    restored = (started(None), f"RESTORED PASS {CASE}")
    passed = receipt(outcome("pass"), case=CASE)
    difference = receipt(outcome("difference"), case=CASE)
    assert passed is not None
    assert difference is not None
    digest = passed.digest
    crash = crash_receipt(CASE, status=-11).digest
    assert lines == (
        started(None),
        f"BASELINE PASS {CASE}",
        started("1"),
        f"KILLED kill: {CASE} difference",
        "SELECTOR OFF fault=kill",
        *restored,
        f"RECEIPTS kill {digest} {difference.digest} {digest}",
        started("2"),
        f"SURVIVED survivor: {CASE} status=pass exit=0",
        "SELECTOR OFF fault=survivor",
        *restored,
        started("3"),
        f"INVALID invalid: {CASE} status=unsupported exit=1",
        "SELECTOR OFF fault=invalid",
        *restored,
        started("4"),
        f"KILLED crash: {CASE} crash exit=-11",
        "SELECTOR OFF fault=crash",
        *restored,
        f"RECEIPTS crash {digest} {crash} {digest}",
    )


def test_a_build_error_names_the_fault_whose_arm_it_is_in() -> None:
    source = b"fn kept() -> u8 { 1 }\nfn played() -> u8 { 2 + 3 }\nfn after() -> u8 { 4 }\n"
    variants = (
        change(source, 1, "2 + 3", "2 - 3"),
        change(source, 2, "2 + 3", "2 * 3"),
    )
    built = accepted(instrument(source, variants, ()))
    faults = (
        Fault(
            name="first",
            responsibility="test",
            file="test.rs",
            before="2 + 3",
            after="2 - 3",
            case="case",
        ),
        Fault(
            name="second",
            responsibility="test",
            file="test.rs",
            before="2 + 3",
            after="2 * 3",
            case="case",
        ),
    )
    sources = {"test.rs": built}

    def named(at: bytes) -> str:
        error = BuildError("invented", "test.rs", built.index(at), 2)
        return named_error(error, sources=sources, faults=faults)

    assert (
        named(b"2 - 3") == "fault first does not compile: invented (test.rs:2)"
    )
    assert (
        named(b"2 * 3") == "fault second does not compile: invented (test.rs:2)"
    )
    for outside in (b"2 + 3", b"{ 4 }", b"{ 1 }"):
        assert named(outside) == "error: invented (test.rs:2)", outside
    assert (
        named_error(BuildError("bare"), sources=sources, faults=faults)
        == "error: bare"
    )
