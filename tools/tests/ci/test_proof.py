import pytest
from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.proof import (
    INPUTS,
    JOBS,
    JobProof,
    Proof,
    ProofError,
    from_toml,
    lacking,
    to_toml,
)

HASHES = FrozenOrderedDict(
    (path, f"{index:064x}") for index, path in enumerate(INPUTS)
)
PROOF = Proof(
    commit="c" * 40,
    tree="t" * 40,
    base="b" * 40,
    base_tree="u" * 40,
    tools="digest",
    recorded="2026-11-29T05:00:00Z",
    inputs=HASHES,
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
        HASHES,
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
        edited('"Cargo.lock"', '"Cargo.toml"'),
        edited('"tools/uv.lock" = ', "dropped = "),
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


STARTED = FrozenList(("rules", "rust", "replay"))


def lacked(
    *,
    tree: str = PROOF.tree,
    base: str = PROOF.base,
    inputs: FrozenOrderedDict[str, str] = HASHES,
    started: FrozenList[str] = STARTED,
) -> FrozenList[str]:
    return lacking(PROOF, tree=tree, base=base, inputs=inputs, started=started)


def test_a_matching_proof_lacks_only_the_jobs_it_holds_no_table_for() -> None:
    assert lacked() == FrozenList(("rust",))


def test_another_tree_needs_every_started_job() -> None:
    assert lacked(tree="x" * 40) == STARTED


def test_another_base_needs_every_started_job() -> None:
    assert lacked(base="x" * 40) == STARTED


@pytest.mark.parametrize("path", INPUTS)
def test_one_changed_input_needs_every_started_job(path: str) -> None:
    inputs = FrozenOrderedDict(
        (name, "f" * 64 if name == path else digest)
        for name, digest in HASHES.items()
    )
    assert lacked(inputs=inputs) == STARTED


def test_nothing_started_needs_nothing() -> None:
    assert lacked(started=FrozenList[str]()) == FrozenList[str]()


def test_every_job_is_a_ci_job() -> None:
    assert lacked(started=JOBS) == FrozenList(
        job for job in JOBS if job not in PROOF.jobs
    )
