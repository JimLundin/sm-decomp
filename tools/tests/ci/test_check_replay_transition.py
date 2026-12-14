from hashlib import sha256
from itertools import starmap
from typing import Final
lazy from collections.abc import Sequence

import pytest
from std.collections import FrozenList

from sm_tools.ci.core.check_replay_transition import (
    Disposition,
    HistoricalClaim,
    InvalidTransitionError,
    PriorClaims,
    Snapshot,
    Transition,
    validate,
)
from sm_tools.ci.shell.check_replay_transition import checked, transition_ledger
from sm_tools.repository.core.data import BaselineCase, ExpectedOutcome

TEXT: Final = "movement first 4\nmovement second 0\n"
DIGEST: Final = sha256(TEXT.encode()).hexdigest()
FLOORS: Final = (("first", 4), ("second", 0))


def prior() -> PriorClaims:
    return PriorClaims(
        source="fixed",
        snapshots=FrozenList((
            Snapshot(
                path="floors.txt",
                digest=DIGEST,
                actual_digest=DIGEST,
                noncomment_lines=2,
                actual_lines=2,
                entries=FrozenList(
                    (f"movement/{name}", FrozenList((count,)))
                    for name, count in FLOORS
                ),
            ),
        )),
        requirements=FrozenList(),
    )


def claim(
    name: str,
    count: int,
    disposition: str = "replaced",
    lost: Sequence[str] = (),
) -> Disposition:
    return Disposition(
        claim=HistoricalClaim(
            key=("floors.txt", f"movement/{name}"),
            digest=DIGEST,
            counts=FrozenList((count,)),
        ),
        kind=disposition,
        reason="Independent scoped witness.",
        witnesses=FrozenList(("movement/case",)),
        losses=FrozenList(lost),
        checks=FrozenList(),
    )


def claims() -> FrozenList[Disposition]:
    return FrozenList(starmap(claim, FLOORS))


def transition(entries: Sequence[Disposition]) -> Transition:
    return Transition(
        source="fixed", claims=FrozenList(entries), checks=FrozenList()
    )


def baseline(*, boundary: bool = False) -> FrozenList[BaselineCase]:
    return FrozenList((
        BaselineCase(
            id="movement/case",
            claim="boundary" if boundary else "behaviour",
            expected=ExpectedOutcome(
                status="unsupported" if boundary else "pass"
            ),
        ),
    ))


def test_zero_floor_still_requires_a_disposition() -> None:
    assert validate(prior(), transition(claims()), baseline=baseline()) == 2
    with pytest.raises(InvalidTransitionError):
        _ = validate(prior(), transition(claims()[:1]), baseline=baseline())


def test_unsupported_is_not_replacement_behaviour_proof() -> None:
    with pytest.raises(InvalidTransitionError):
        _ = validate(
            prior(), transition(claims()), baseline=baseline(boundary=True)
        )


def test_retirement_requires_an_explicit_loss() -> None:
    retired = FrozenList((claim("first", 4, "retired"), claim("second", 0)))
    with pytest.raises(InvalidTransitionError):
        _ = validate(prior(), transition(retired), baseline=baseline())
    disclosed = FrozenList((
        claim("first", 4, "retired", ("former complete-row coverage",)),
        claim("second", 0),
    ))
    assert validate(prior(), transition(disclosed), baseline=baseline()) == 2


def test_duplicate_and_modified_history_are_rejected() -> None:
    with pytest.raises(InvalidTransitionError):
        _ = validate(
            prior(),
            transition(FrozenList((*claims(), claim("first", 4)))),
            baseline=baseline(),
        )
    with pytest.raises(InvalidTransitionError):
        _ = validate(
            prior(),
            transition(FrozenList((claim("first", 3), claim("second", 0)))),
            baseline=baseline(),
        )


@pytest.mark.parametrize("format_number", FrozenList(("true", "1.0", '"1"')))
def test_transition_ledger_requires_the_integer_format(
    format_number: str,
) -> None:
    text = f"""format = 1
source = "fixed"
status = "reviewed"
review_sha256 = "{"a" * 64}"
claim = []
"""
    assert transition_ledger("transition.toml", text).source == "fixed"
    try:
        _ = transition_ledger(
            "transition.toml",
            text.replace("format = 1", f"format = {format_number}"),
        )
    except ValueError:
        return
    pytest.fail("accepted a noninteger transition format")


def test_ledger_rejects_boolean_as_historical_count() -> None:
    snapshots = """source = "fixed"
snapshot = []
[[requirement]]
source_path = "content-tests.rs"
source_sha256 = "{digest}"
identity = "content/pose"
before_values = [1]
meaning = "pose content integrity"
""".format(digest="b" * 64)
    ledger = """format = 1
source = "fixed"
status = "reviewed"
review_sha256 = "{review}"
[[claim]]
source_path = "content-tests.rs"
source_sha256 = "{digest}"
identity = "content/pose"
before_values = [1]
disposition = "internal"
reason = "content test retained"
witness_case_ids = []
test_ids = ["pose"]
lost_observations = []
[[development_check]]
id = "pose"
status = "pass"
receipt_sha256 = "{receipt}"
""".format(review="a" * 64, digest="b" * 64, receipt="c" * 64)
    assert checked(snapshots, ledger, cases=FrozenList()).status == 0
    assert (
        checked(
            snapshots, ledger.replace("c" * 64, "x" * 64), cases=FrozenList()
        ).status
        == 1
    )
    assert (
        checked(
            snapshots,
            ledger.replace('status = "pass"', 'status = "fail"'),
            cases=FrozenList(),
        ).status
        == 1
    )
    assert (
        checked(
            snapshots, ledger.replace("[1]", "[true]"), cases=FrozenList()
        ).status
        == 1
    )
