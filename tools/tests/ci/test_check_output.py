from json import dumps
from queue import SimpleQueue
from re import fullmatch
from typing import Final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.shell.interfaces.ci.check_output import stream_checks


def test_standards_stream_prints_each_finding_once(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    finding = FrozenOrderedDict.of({
        "rule": "structure",
        "path": "tools/example.py",
        "line": 3,
        "message": "split the long routine",
    })
    unit = FrozenOrderedDict.of({
        "record": "check",
        "language": "python",
        "check": "rules",
        "status": "failed",
        "kind": "check",
        "key": "example",
        "reason": None,
        "logged": FrozenOrderedDict.of({
            "log": "/fixture/lint.log",
            "seconds": 0.25,
        }),
        "findings": (
            finding,
            finding,
            FrozenOrderedDict.of({**finding, "line": 5}),
        ),
    })
    records = (
        *(
            dumps(FrozenOrderedDict.of({**unit, "scope": scope}), default=dict)
            for scope in ("a", "b")
        ),
        '{"status":"failed","errors":[],"logs":"/fixture","indexing":{"refreshes":1,"seconds":0.25},"record":"run"}',
    )
    report = tmp_path / "checks"
    _ = report.write_text("\n".join(records) + "\n", encoding="utf-8")
    streamed = SimpleQueue[str]()
    assert (
        stream_checks(
            FrozenList("sh", "-c", 'cat "$1"; exit 1', "checks", str(report)),
            on_line=streamed.put,
        )
        == 1
    )

    assert FrozenList.of(capsys.readouterr().out.splitlines()) == (
        "python rules: log at /fixture/lint.log",
        "tools/example.py:3: [structure] split the long routine",
        "tools/example.py:5: [structure] split the long routine",
        "python rules: 2 failed",
    )
    assert (
        FrozenList.of(streamed.get_nowait().rstrip() for _ in records)
        == records
    )
    assert streamed.empty()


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


def test_stream_uses_fresh_records_and_keeps_paths_private(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    directory = tmp_path / ".local/share/telemetry/standards"
    directory.mkdir(parents=True)
    _ = (directory / "traces-1.jsonl").write_text("invalid")
    _ = (tmp_path / "sample").write_text(TRACE)
    _ = (tmp_path / "result").write_text(ROW)
    status = stream_checks(
        FrozenList(
            "sh",
            "-ec",
            """
now=$(date +%s%N)
sed "s/START/$((now-1000))/;s/END/$now/" sample > .local/share/telemetry/standards/traces-2.jsonl
cat result
""",
        ),
        env=FrozenOrderedDict.of({"HOME": str(tmp_path)}),
        cwd=tmp_path,
        measure=True,
    )
    assert status == 0
    captured = capsys.readouterr()
    assert captured.out == "rust rules: 1 passed\n"
    group, other = captured.err.splitlines()
    assert group == "TIMING ci check rust rules seconds=0.000001"
    assert fullmatch(r"TIMING ci outside-checks seconds=[0-9.]+", other)


@pytest.mark.parametrize("status", FrozenList(0, 17))
def test_broken_traces_do_not_change_the_check_result(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    status: int,
) -> None:
    found = stream_checks(
        FrozenList(
            "sh",
            "-ec",
            f"""
mkdir -p .local/share/telemetry/standards
echo 'private' > .local/share/telemetry/standards/traces-1.jsonl
echo '{ROW}'
exit {status}
""",
        ),
        env=FrozenOrderedDict.of({"HOME": str(tmp_path)}),
        cwd=tmp_path,
        measure=True,
    )
    assert found == status
    captured = capsys.readouterr()
    assert captured.out == "rust rules: 1 passed\n"
    assert not captured.err
