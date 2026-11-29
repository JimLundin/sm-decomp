import pytest
from ordered import FrozenOrderedDict

from sm_tools.ci.core.proof import (
    JobProof,
    Proof,
    ProofError,
    from_toml,
    status_context,
    to_toml,
)

PROOF = Proof(
    commit="c" * 40,
    tree="t" * 40,
    base="b" * 40,
    base_tree="u" * 40,
    tools="digest",
    recorded="2026-11-29T05:00:00Z",
    jobs=FrozenOrderedDict((
        ("rules", JobProof(41, 'GATE OK 1a2b3c4d5 land/"quoted"\\path')),
        ("replay", JobProof(212, "control \x1b and tab\t")),
    )),
)


def test_a_proof_round_trips() -> None:
    assert from_toml(to_toml(PROOF)) == PROOF


def test_jobs_come_back_in_ci_order() -> None:
    assert tuple(from_toml(to_toml(PROOF)).jobs) == ("rules", "replay")


def test_a_proof_with_no_jobs_reads() -> None:
    empty = Proof(
        PROOF.commit,
        PROOF.tree,
        PROOF.base,
        PROOF.base_tree,
        PROOF.tools,
        PROOF.recorded,
        FrozenOrderedDict(),
    )
    assert from_toml(to_toml(empty)).jobs == FrozenOrderedDict()


def edited(old: str, new: str) -> str:
    source = to_toml(PROOF)
    assert old in source
    return source.replace(old, new, 1)


@pytest.mark.parametrize(
    "source",
    [
        edited("version = 1", "version = 2"),
        edited('tree = "' + "t" * 40 + '"\n', ""),
        edited('tree = "', "tree = 3 #"),
        edited("[jobs.rules]", "[jobs.lint]"),
        edited("seconds = 41", "seconds = -1"),
        edited("seconds = 41", "seconds = true"),
        edited("seconds = 41", 'seconds = "41"'),
        edited("version = 1", "version = 1\nextra = 0"),
        "not = toml = at all",
    ],
)
def test_a_malformed_proof_is_refused(source: str) -> None:
    with pytest.raises(ProofError):
        _ = from_toml(source)


def test_a_job_posts_under_its_local_context() -> None:
    assert status_context("replay") == "local/replay"
