from json import dumps
from queue import SimpleQueue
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
            FrozenList(("sh", "-c", 'cat "$1"; exit 1', "checks", str(report))),
            on_line=streamed.put,
        )
        == 1
    )

    assert FrozenList(capsys.readouterr().out.splitlines()) == (
        "python rules: log at /fixture/lint.log",
        "tools/example.py:3: [structure] split the long routine",
        "tools/example.py:5: [structure] split the long routine",
        "python rules: 2 failed",
    )
    assert (
        FrozenList(streamed.get_nowait().rstrip() for _ in records) == records
    )
    assert streamed.empty()
