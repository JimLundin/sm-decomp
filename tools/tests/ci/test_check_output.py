import json
lazy from collections.abc import Callable

import pytest
from sm_tools.ci.shell import check_output


def test_standards_stream_prints_each_finding_once(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    finding = {
        "rule": "structure",
        "path": "tools/example.py",
        "line": 3,
        "message": "split the long routine",
    }
    unit = {
        "record": "check",
        "language": "python",
        "check": "rules",
        "status": "failed",
        "findings": [finding],
    }

    def lines(
        *_command: str, consume: Callable[[str], None], **_kwargs: object
    ) -> int:
        for scope in ("a", "b"):
            consume(json.dumps(dict(unit, scope=scope)))
        consume(json.dumps({"record": "run", "status": "failed"}))
        return 1

    monkeypatch.setattr(check_output, "lines", lines)
    streamed: list[str] = []
    assert check_output.stream_checks(("checks",), on_line=streamed.append) == 1

    output = capsys.readouterr().out.splitlines()
    assert output == [
        "tools/example.py:3: [structure] split the long routine",
        "python rules: 2 failed",
    ]
    assert len(streamed) > len(output)
