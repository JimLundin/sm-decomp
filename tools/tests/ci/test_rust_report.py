from pathlib import PurePosixPath
from typing import Final

import pytest
from std.collections import FrozenList

from sm_tools.shell.interfaces.ci.rust_report import audit_findings

HUD_LINE: Final = 21
SYNTAX: Final = b'{"rule":"construct-item-type","path":"crates/app/tests/audit_controls.rs","line":1,"message":"alias"}'
COMPILER: Final = b'{"rule":"discarded-result-error","path":"crates/app/tests/audit_controls.rs","line":5,"message":"discarded"}'
FINDING: Final = b'{"rule":"discarded-result-error","path":"crates/clean/hud/src/figures.rs","line":21,"message":"discarded"}'
RUN: Final = b'{"record":"run","status":"failed","errors":[]}'


def rules(*rows: bytes) -> bytes:
    header = b'{"record":"check","language":"rust","check":"rules","scope":".","status":"failed","reason":null,"findings":['
    return header + b",".join(rows) + b"]}\n"


def test_audit_controls_are_the_only_findings_removed_from_the_report() -> None:
    assert not audit_findings(rules(SYNTAX, COMPILER) + RUN, 1)
    data = rules(SYNTAX, COMPILER, FINDING, FINDING) + RUN
    first, second = audit_findings(data, 1)
    assert first == second
    assert first.path == PurePosixPath("crates/clean/hud/src/figures.rs")
    assert first.crate == "hud"
    assert first.line == HUD_LINE
    assert first.rule == "discarded-result-error"


@pytest.mark.parametrize(
    ("data", "status"),
    FrozenList((
        (rules(SYNTAX, COMPILER) + RUN, 0),
        (rules(SYNTAX, COMPILER) + RUN, 2),
        (rules(SYNTAX, COMPILER), 1),
        (rules(SYNTAX, COMPILER) + RUN[:-1], 1),
        (rules(SYNTAX, COMPILER) + RUN + b"\n" + RUN, 1),
        (rules(SYNTAX, COMPILER) + RUN.replace(b"[]", b'["tool error"]'), 1),
        (
            rules(SYNTAX, COMPILER).replace(b"null", b'{"text":"no compiler"}')
            + RUN,
            1,
        ),
        (rules(SYNTAX, COMPILER).replace(b'"rules"', b'"lint"') + RUN, 1),
        (rules(COMPILER, FINDING) + RUN, 1),
        (rules(SYNTAX, FINDING) + RUN, 1),
        (rules(SYNTAX, COMPILER.replace(b":5", b":6")) + RUN, 1),
        (rules(SYNTAX, COMPILER, FINDING.replace(b"crates/", b"../")) + RUN, 1),
    )),
)
def test_partial_or_uncontrolled_audits_cannot_establish_a_delta(
    data: bytes,
    status: int,
) -> None:
    with pytest.raises(SystemExit):
        _ = audit_findings(data, status)


def test_unlocated_policy_findings_identify_the_rule_and_file() -> None:
    stale = b'{"rule":"stale-exception","path":"exceptions.toml","line":null,"message":"stale"}'
    with pytest.raises(
        SystemExit, match=r"stale-exception in exceptions\.toml"
    ):
        _ = audit_findings(rules(SYNTAX, COMPILER, stale) + RUN, 1)


def test_unavailable_audit_inputs_report_the_runner_error() -> None:
    data = b'{"record":"run","status":"error","errors":["input unavailable"]}\n'
    with pytest.raises(SystemExit, match=r"status 2 .*input unavailable"):
        _ = audit_findings(data, 2)
