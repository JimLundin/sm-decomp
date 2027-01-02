from re import fullmatch
from sys import executable
from typing import Final
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Ok
lazy from std.collections import OrderedSequence

from sm_tools.shell.interfaces.ci.measurements import (
    MAX_FILE,
    PACKAGES,
    Interval,
    Sample,
    coverage,
    dependency_summary,
    summarize,
)

DEPENDENCY: Final = "Loading configuration file at /private/librarian/deps/"
TRACE: Final = (
    '{"resourceSpans":[{"scopeSpans":[{"spans":[{"name":"check",'
    '"startTimeUnixNano":"START","endTimeUnixNano":"END","attributes":['
    '{"key":"language","value":{"stringValue":"rust"}},'
    '{"key":"check","value":{"stringValue":"rules"}},'
    '{"key":"units","value":{"intValue":"1"}},'
    '{"key":"key","value":{"stringValue":"/private/input"}}]}]}]}]}'
)


def configs() -> OrderedSequence[str]:
    return FrozenList.of(
        f"{DEPENDENCY}{package}/{'a' * 40}/{'b' * 64}/.{'c' * 64}-tmp/pyrightconfig.json"
        for package in PACKAGES
    )


def test_keys_require_each_dependency_once_and_ignore_staging_names(
    capsys: pytest.CaptureFixture[str],
) -> None:
    paths = configs()
    dependency_summary(paths)
    expected = capsys.readouterr().err
    assert fullmatch(r"DEPENDENCIES ci v1 [0-9a-f]{64}\n", expected)
    dependency_summary(
        line.replace("private", "runner").replace("-tmp", "-next")
        for line in reversed(paths)
    )
    assert capsys.readouterr().err == expected
    dependency_summary(line.replace("c" * 64, "d" * 64) for line in paths)
    changed = capsys.readouterr().err
    assert changed
    assert changed != expected
    first, *_, last = paths
    dependency_summary(paths[:-1])
    dependency_summary((*paths, first))
    dependency_summary((*paths[:-1], first))
    dependency_summary((*paths[:-1], last.replace("b" * 64, "d" * 64)))
    dependency_summary((*paths[:-1], last.replace("a" * 40, "unknown")))
    assert not capsys.readouterr().err


def test_concurrent_groups_are_charged_only_once() -> None:
    rows = FrozenList.of(
        Interval(subject="rust test", units=1, start=a, end=b)
        for a, b in ((50, 61), (1, 7), (5, 12), (6, 8), (42, 50))
    )
    assert coverage(rows) == 30


def test_stale_unrelated_or_incomplete_spans_give_no_timings(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    directory = tmp_path / ".local/share/telemetry/standards"
    directory.mkdir(parents=True)
    sample = Sample(home=tmp_path, previous=FrozenOrderedSet(), start=50)
    expected = FrozenOrderedDict.of({"rust rules": 1})
    assert isinstance(summarize(sample, expected), Ok)
    current = TRACE.replace("START", "51").replace("END", "60")
    for text in (
        current.replace("51", "49"),
        current.replace("60", "50"),
        current.replace("rules", "other"),
        current.replace('"1"', '"2"'),
        current + "\n" + current,
    ):
        _ = (directory / "traces-2.jsonl").write_text(text)
        _ = summarize(sample, expected)
    _ = (directory / "traces-2.jsonl").write_text(current)
    _ = (directory / "traces-3.jsonl").write_bytes(b" " * (MAX_FILE + 1))
    _ = summarize(sample, expected)
    assert not capsys.readouterr().err


def test_report_keeps_the_graph_and_matches_the_checks_key(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    paths = configs()
    keys = "\n".join(reversed(paths))
    _ = (tmp_path / "keys").write_text(keys)
    mapper = tmp_path / "mapper"
    _ = mapper.write_text("#!/bin/sh\ncat keys >&2\necho graph\n")
    mapper.chmod(0o755)
    done = run(
        executable,
        "-I",
        "-c",
        """from pathlib import Path
from sm_tools.shell.interfaces.ci.codebase import code_graph
print(code_graph(Path.cwd(),librarian='./mapper'),end='')
""",
        env=FrozenOrderedDict.of({"GITHUB_ACTIONS": "true"}),
        cwd=str(tmp_path),
    )
    assert done.returncode == 0
    assert done.stdout == "graph\n"
    dependency_summary(paths)
    assert done.stderr == capsys.readouterr().err
