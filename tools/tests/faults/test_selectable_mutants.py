from typing import Final, assert_never
lazy from pathlib import Path, PurePosixPath

import pytest
from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence
from std.result import Err, Ok
lazy from std.result import Result

from sm_tools.core.engine_runner import BuildError
from sm_tools.core.faults.check_mutants import (
    Fault,
    SourceKey,
    crash_receipt,
    require_unique_anchor,
    rule_coverage,
)
from sm_tools.core.faults.selectable_faults import (
    Replacement,
    instrument_file,
    named_error,
)
from sm_tools.core.repository.rust import parse
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.faults.check_mutants import (
    Build,
    capture,
    receipt,
    replay_selectable,
    scratch_files,
)
from tests.faults.outcomes import (
    ReplayFixture,
    bare_refusal,
    outcome,
    replay_bin,
)
from tests.samples import sample

CASE: Final = "audio/example"


def generated(result: Result[bytes, ValueError]) -> bytes:
    match result:
        case Ok(value):
            return value
        case Err(error):
            raise error
        case _:
            assert_never(result)


def change(source: bytes, ordinal: int, before: str, after: str) -> Replacement:
    fault = Fault(
        name=str(ordinal),
        responsibility="test",
        file=SourceKey("test.rs"),
        before=before,
        after=after,
        case="case",
    )
    anchor = require_unique_anchor(fault, source=source)
    assert isinstance(anchor, Ok)
    return Replacement(
        ordinal=ordinal,
        start=anchor.value,
        before=before.encode(),
        after=after.encode(),
    )


def instrument(
    source: bytes,
    variants: OrderedSequence[Replacement],
    callers: OrderedSequence[str],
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
            sample("before_instrumentation"),
            sample("after_instrumentation"),
        ),
        change(source, 2, "x + 1", "x - 1"),
        change(source, 3, "x + 1", "x + 10"),
    )
    result = instrument(
        source,
        FrozenList.of(variants),
        FrozenList("outer"),
    )
    instrumented = generated(result)
    executable = tmp_path / "switch"
    _ = output(
        "rustc",
        "--edition=2024",
        "-",
        "-o",
        str(executable),
        cwd=tmp_path,
        stdin=instrumented,
        check=True,
    )
    scores = FrozenList.of(
        output(str(executable), str(ordinal), cwd=tmp_path, check=True)
        .stdout.decode()
        .strip()
        for ordinal in (0, 1, 2, 3, 0)
    )
    assert scores == ("8", "20", "4", "26", "8")


def test_refuses_edits_outside_a_body_and_overlapping_nested_functions() -> (
    None
):
    source = b"const N: u8 = 7; fn run() -> u8 { const fn inner() -> u8 { 2 } inner() + 3 }"
    for variants, callers in (
        (
            (change(source, 1, "N: u8 = 7", "N: u8 = 9"),),
            (),
        ),
        (
            (change(source, 1, "inner() + 3", "inner() - 3"),),
            ("inner",),
        ),
        ((), ("missing",)),
    ):
        result = instrument(
            source, FrozenList.of(variants), FrozenList.of(callers)
        )
        assert isinstance(result, Err)
    result = instrument(
        source,
        FrozenList(change(source, 1, "{ 2 }", "{ 4 }")),
        FrozenList(),
    )
    nested = generated(result)
    guarded = (
        b"fn inner() -> u8 { match ::gamma_rt::active() {"
        b" /* fault 1 */ 1 => { 4 }, /* original */ _ => { 2 } } }"
    )
    assert nested == source.replace(
        b"const fn inner() -> u8 { 2 }", b" " + guarded
    )


def launches_until_refused(root: Path, edit_at: int) -> int:
    fault = Fault(
        name="sample",
        responsibility="audio",
        file=SourceKey("source.rs"),
        before="old",
        after="new",
        case=CASE,
    )
    tree = root / "source"
    tree.mkdir(parents=True)
    scenario = tree / "scenario.toml"
    _ = scenario.write_text("original")
    frozen = capture(tree, listing=scratch_files)
    calls = root / "calls.log"
    healthy = (0, outcome("pass"))
    binary = replay_bin(
        root / "tools",
        calls=calls,
        fixture=ReplayFixture(
            by_call=FrozenList(healthy, (1, outcome("difference")), healthy),
            edit=(edit_at, scenario),
        ),
    )
    with pytest.raises(ValueError, check=bare_refusal):
        _ = replay_selectable(
            Build(
                tree=tree,
                executable=binary,
                environment=FrozenOrderedDict[str, str](),
            ),
            faults=FrozenOrderedDict.of({1: fault}),
            frozen=frozen,
            workers=1,
        )
    return len(calls.read_text(encoding="utf-8").splitlines())


def test_worker_validates_the_private_inputs_used_for_replay(
    tmp_path: Path,
) -> None:
    for edit_at, launched in ((1, 1), (2, 3), (3, 3)):
        root = tmp_path / str(edit_at)
        assert launches_until_refused(root, edit_at) == launched


def test_shared_executable_restores_in_a_fresh_process_and_credits_each_rule(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    faults = FrozenList.of(
        Fault(
            name=name,
            responsibility="audio",
            file=SourceKey("source.rs"),
            before="old",
            after="new",
            case=CASE,
            rule=name,
        )
        for name in ("first", "second")
    )
    tree = tmp_path / "source"
    tree.mkdir()
    calls = tmp_path / "calls.log"
    failure = (1, outcome("difference"))
    binary = replay_bin(
        tmp_path / "immutable",
        calls=calls,
        default=(0, outcome("pass")),
        by_selector=FrozenOrderedDict.of({"1": failure, "2": failure}),
    )
    ordinals = FrozenOrderedDict(source=enumerate(faults, 1))
    assert not replay_selectable(
        Build(
            tree=tree,
            executable=binary,
            environment=FrozenOrderedDict[str, str](),
        ),
        faults=ordinals,
        frozen=capture(tree, listing=scratch_files),
        workers=1,
    )
    assert FrozenList.of(calls.read_text(encoding="utf-8").splitlines()) == (
        "",
        "1",
        "",
        "2",
        "",
    )
    log = capsys.readouterr().out
    assert rule_coverage(
        FrozenList("first", "second"),
        faults=faults,
        logs=FrozenList(log),
    ) == (
        "first: killed through first",
        "second: killed through second",
        "Unassigned faults: 0",
    )


def manifest_order_log() -> FrozenList[str]:
    replay = f"TIMING replay case={CASE}"
    restored = (replay, f"RESTORED PASS {CASE}")
    passed = receipt(outcome("pass"), case=CASE)
    difference = receipt(outcome("difference"), case=CASE)
    assert passed is not None
    assert difference is not None
    digest = passed.digest
    crash = crash_receipt(CASE, status=-11).digest
    return FrozenList(
        replay,
        f"BASELINE PASS {CASE}",
        replay,
        f"KILLED kill: {CASE} difference at cut 3 on audio.reply0",
        "SELECTOR OFF fault=kill",
        *restored,
        f"RECEIPTS kill {digest} {difference.digest} {digest}",
        replay,
        f"SURVIVED survivor: {CASE} status=pass exit=0",
        "SELECTOR OFF fault=survivor",
        *restored,
        replay,
        f"INVALID invalid: {CASE} status=unsupported exit=1",
        "SELECTOR OFF fault=invalid",
        *restored,
        replay,
        f"KILLED crash: {CASE} crash exit=-11",
        "SELECTOR OFF fault=crash",
        *restored,
        f"RECEIPTS crash {digest} {crash} {digest}",
    )


def test_parallel_faults_report_each_verdict_whole_in_manifest_order(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    faults = FrozenList.of(
        Fault(
            name=name,
            responsibility="audio",
            file=SourceKey("source.rs"),
            before="old",
            after="new",
            case=CASE,
        )
        for name in ("kill", "survivor", "invalid", "crash")
    )
    tree = tmp_path / "source"
    tree.mkdir()
    calls = tmp_path / "calls.log"
    binary = replay_bin(
        tmp_path / "tools",
        calls=calls,
        default=(0, outcome("pass")),
        by_selector=FrozenOrderedDict.of({
            "1": (1, outcome("difference")),
            "2": (0, outcome("pass")),
            "3": (1, outcome("unsupported")),
            "4": (-11, ""),
        }),
        fixture=ReplayFixture(wait_for_last=True),
    )
    ordinals = FrozenOrderedDict(source=enumerate(faults, 1))
    assert replay_selectable(
        Build(
            tree=tree,
            executable=binary,
            environment=FrozenOrderedDict[str, str](),
        ),
        faults=ordinals,
        frozen=capture(tree, listing=scratch_files),
        workers=4,
    ) == (
        f"SURVIVED survivor: {CASE} status=pass exit=0",
        f"INVALID invalid: {CASE} status=unsupported exit=1",
    )
    assert calls.with_suffix(".last").is_file()
    lines = FrozenList.of(
        prefix
        for prefix, _, _ in (
            line.partition(" seconds=")
            for line in capsys.readouterr().out.splitlines()
        )
        if not prefix.startswith("TIMING input-check")
    )
    assert lines == manifest_order_log()


def test_a_build_error_names_the_fault_whose_arm_it_is_in() -> None:
    source = b"fn kept() -> u8 { 1 }\nfn played() -> u8 { 2 + 3 }\nfn after() -> u8 { 4 }\n"
    variants = (
        change(source, 1, "2 + 3", "2 - 3"),
        change(source, 2, "2 + 3", "2 * 3"),
    )
    result = instrument(source, FrozenList.of(variants), FrozenList())
    built = generated(result)
    faults = (
        Fault(
            name="first",
            responsibility="test",
            file=SourceKey("test.rs"),
            before="2 + 3",
            after="2 - 3",
            case="case",
        ),
        Fault(
            name="second",
            responsibility="test",
            file=SourceKey("test.rs"),
            before="2 + 3",
            after="2 * 3",
            case="case",
        ),
    )
    sources = FrozenOrderedDict.of({PurePosixPath("test.rs"): built})

    def named(at: bytes) -> str:
        error = BuildError(
            message="invented",
            file=PurePosixPath("test.rs"),
            start=built.index(at),
            line=2,
        )
        return named_error(error, sources=sources, faults=FrozenList.of(faults))

    assert (
        named(b"2 - 3") == "fault first does not compile: invented (test.rs:2)"
    )
    assert (
        named(b"2 * 3") == "fault second does not compile: invented (test.rs:2)"
    )
    for outside in (b"2 + 3", b"{ 4 }", b"{ 1 }"):
        assert named(outside) == "error: invented (test.rs:2)", outside
    assert (
        named_error(
            BuildError(message="bare"),
            sources=sources,
            faults=FrozenList.of(faults),
        )
        == "error: bare"
    )
