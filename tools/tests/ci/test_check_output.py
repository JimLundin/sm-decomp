from json import dumps
from queue import SimpleQueue
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
lazy from pytest import CaptureFixture

from sm_tools.ci.shell.check_output import stream_checks


def test_standards_stream_prints_each_finding_once(
    tmp_path: Path, capsys: CaptureFixture[str]
) -> None:
    finding = FrozenOrderedDict({
        "rule": "structure",
        "path": "tools/example.py",
        "line": 3,
        "message": "split the long routine",
    })
    unit = FrozenOrderedDict({
        "record": "check",
        "language": "python",
        "check": "rules",
        "status": "failed",
        "findings": (finding,),
    })
    records = (
        *(
            dumps(FrozenOrderedDict({**unit, "scope": scope}), default=dict)
            for scope in ("a", "b")
        ),
        '{"record":"run","status":"failed"}',
    )
    report = tmp_path / "checks"
    _ = report.write_text("\n".join(records) + "\n", encoding="utf-8")
    streamed = SimpleQueue[str]()
    assert (
        stream_checks(
            ("sh", "-c", 'cat "$1"; exit 1', "checks", str(report)),
            on_line=streamed.put,
        )
        == 1
    )

    assert FrozenList(capsys.readouterr().out.splitlines()) == (
        "tools/example.py:3: [structure] split the long routine",
        "python rules: 2 failed",
    )
    assert (
        FrozenList(streamed.get_nowait().rstrip() for _ in records) == records
    )
    assert streamed.empty()
