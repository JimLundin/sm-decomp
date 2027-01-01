from re import fullmatch
from sys import executable
from typing import Final
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Ok

from sm_tools.shell.interfaces.ci.check_output import stream_checks
from sm_tools.shell.interfaces.ci.measurements import (
    PACKAGES,
    Interval,
    Sample,
    coverage,
    dependency_summary,
    summarize,
)

DEPENDENCY: Final = "Loading configuration file at /private/librarian/deps/"
ROW: Final = (
    '{"record":"check","check":"rules","language":"rust","status":"passed"}'
)
TRACE: Final = (
    '{"resourceSpans":[{"scopeSpans":[{"spans":[{"name":"check",'
    '"startTimeUnixNano":"START","endTimeUnixNano":"END","attributes":['
    '{"key":"language","value":{"stringValue":"rust"}},'
    '{"key":"check","value":{"stringValue":"rules"}},'
    '{"key":"units","value":{"intValue":"1"}},'
    '{"key":"key","value":{"stringValue":"/private/input"}}]}]}]}]}'
)


def configs() -> FrozenList[str]:
    return FrozenList(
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
    dependency_summary(paths[:-1])
    dependency_summary((*paths, paths[0]))
    dependency_summary((*paths[:-1], paths[0]))
    dependency_summary((*paths[:-1], paths[-1].replace("b" * 64, "d" * 64)))
    dependency_summary((*paths[:-1], paths[-1].replace("a" * 40, "unknown")))
    assert not capsys.readouterr().err


def test_concurrent_groups_are_charged_only_once() -> None:
    rows = FrozenList(
        Interval(subject="rust test", units=1, start=a, end=b)
        for a, b in ((50, 61), (1, 7), (5, 12), (6, 8), (42, 50))
    )
    assert coverage(rows) == 30


def test_stream_uses_fresh_records_and_keeps_paths_private(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    directory = tmp_path / ".local/share/telemetry/standards"
    directory.mkdir(parents=True)
    _ = (directory / "traces-1.jsonl").write_text("invalid")
    _ = (tmp_path / "sample").write_text(TRACE)
    _ = (tmp_path / "result").write_text("\n".join((*configs(), ROW)))
    status = stream_checks(
        FrozenList((
            "sh",
            "-ec",
            """
now=$(date +%s%N)
sed "s/START/$((now-1000))/;s/END/$now/" sample > .local/share/telemetry/standards/traces-2.jsonl
cat result
""",
        )),
        env=FrozenOrderedDict.of({"HOME": str(tmp_path)}),
        cwd=tmp_path,
        measure=True,
    )
    assert status == 0
    captured = capsys.readouterr()
    assert captured.out == "rust rules: 1 passed\n"
    key, group, other = captured.err.splitlines()
    assert fullmatch(r"DEPENDENCIES ci v1 [0-9a-f]{64}", key)
    assert group == "TIMING ci check rust rules seconds=0.000001"
    assert fullmatch(r"TIMING ci outside-checks seconds=[0-9.]+", other)


@pytest.mark.parametrize("status", FrozenList((0, 17)))
def test_broken_traces_do_not_change_the_check_result(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    status: int,
) -> None:
    found = stream_checks(
        FrozenList((
            "sh",
            "-ec",
            f"""
mkdir -p .local/share/telemetry/standards
echo 'private' > .local/share/telemetry/standards/traces-1.jsonl
echo '{ROW}'
exit {status}
""",
        )),
        env=FrozenOrderedDict.of({"HOME": str(tmp_path)}),
        cwd=tmp_path,
        measure=True,
    )
    assert found == status
    captured = capsys.readouterr()
    assert captured.out == "rust rules: 1 passed\n"
    assert not captured.err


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
    assert not capsys.readouterr().err


def test_report_keeps_the_graph_and_matches_the_checks_key(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    _ = (tmp_path / "keys").write_text("\n".join(reversed(configs())))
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
    dependency_summary(configs())
    assert done.stderr == capsys.readouterr().err
