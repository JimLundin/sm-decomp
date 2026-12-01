import hashlib
from itertools import starmap
lazy from collections.abc import Sequence

import pytest
from ordered import FrozenList

from sm_tools.ci.core.check_replay_transition import (
    DevelopmentCheck,
    Disposition,
    HistoricalClaim,
    InvalidTransitionError,
    PriorClaims,
    Requirement,
    Snapshot,
    Transition,
    checked,
    validate,
)
lazy from sm_tools.repository.data import BaselineCase

TEXT = "movement first 4\nmovement second 0\n"
DIGEST = hashlib.sha256(TEXT.encode()).hexdigest()
FLOORS = (("first", 4), ("second", 0))
REQUIREMENT = Requirement(
    HistoricalClaim(
        ("content-tests.rs", "content/pose"), "b" * 64, FrozenList((1,))
    ),
    "pose content integrity",
)


def prior(requirements: Sequence[Requirement] = ()) -> PriorClaims:
    return PriorClaims(
        "fixed",
        FrozenList((Snapshot("floors.txt", TEXT, DIGEST, 2),)),
        FrozenList(requirements),
    )


def claim(
    name: str,
    count: int,
    disposition: str = "replaced",
    lost: Sequence[str] = (),
) -> Disposition:
    return Disposition(
        HistoricalClaim(
            ("floors.txt", f"movement/{name}"), DIGEST, FrozenList((count,))
        ),
        disposition,
        "Independent scoped witness.",
        FrozenList(("movement/case",)),
        FrozenList(lost),
        FrozenList(),
    )


def claims() -> list[Disposition]:
    return list(starmap(claim, FLOORS))


def transition(
    entries: Sequence[Disposition], checks: Sequence[DevelopmentCheck] = ()
) -> Transition:
    return Transition(
        1,
        "fixed",
        "reviewed",
        "a" * 64,
        FrozenList(entries),
        FrozenList(checks),
    )


def baseline(*, boundary: bool = False) -> FrozenList[BaselineCase]:
    return FrozenList((
        {
            "id": "movement/case",
            "claim": "boundary" if boundary else "behaviour",
            "expected": {"status": "unsupported" if boundary else "pass"},
        },
    ))


def test_zero_floor_still_requires_a_disposition() -> None:
    assert validate(prior(), transition(claims()), baseline()) == 2
    with pytest.raises(InvalidTransitionError):
        _ = validate(prior(), transition(claims()[:1]), baseline())


def test_unsupported_is_not_replacement_behaviour_proof() -> None:
    with pytest.raises(InvalidTransitionError):
        _ = validate(prior(), transition(claims()), baseline(boundary=True))


def test_retirement_requires_an_explicit_loss() -> None:
    retired = [claim("first", 4, "retired"), claim("second", 0)]
    with pytest.raises(InvalidTransitionError):
        _ = validate(prior(), transition(retired), baseline())
    disclosed = [
        claim("first", 4, "retired", ("former complete-row coverage",)),
        claim("second", 0),
    ]
    assert validate(prior(), transition(disclosed), baseline()) == 2


def test_duplicate_and_modified_history_are_rejected() -> None:
    with pytest.raises(InvalidTransitionError):
        _ = validate(
            prior(), transition([*claims(), claim("first", 4)]), baseline()
        )
    with pytest.raises(InvalidTransitionError):
        _ = validate(
            prior(),
            transition([claim("first", 3), claim("second", 0)]),
            baseline(),
        )


def test_internal_content_receipt_requires_a_sha256_pin() -> None:
    internal = Disposition(
        REQUIREMENT.claim,
        "internal",
        "content test retained",
        FrozenList(),
        FrozenList(),
        FrozenList(("pose",)),
    )
    entries = [*claims(), internal]

    def receipt(digest: str) -> FrozenList[DevelopmentCheck]:
        return FrozenList((DevelopmentCheck("pose", "pass", digest),))

    with pytest.raises(InvalidTransitionError):
        _ = validate(
            prior((REQUIREMENT,)),
            transition(entries, receipt("x" * 64)),
            baseline(),
        )
    assert (
        validate(
            prior((REQUIREMENT,)),
            transition(entries, receipt("c" * 64)),
            baseline(),
        )
        == 3
    )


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
    assert checked(snapshots, ledger, FrozenList()).status == 0
    assert (
        checked(snapshots, ledger.replace("[1]", "[true]"), FrozenList()).status
        == 1
    )
