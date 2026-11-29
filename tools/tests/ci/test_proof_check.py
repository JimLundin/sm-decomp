import hashlib
lazy from pathlib import Path

from ordered import FrozenList, FrozenOrderedDict
import pytest

from sm_tools.ci.core.proof import (
    INPUTS,
    JOBS,
    PROOF_REF,
    JobProof,
    Proof,
    to_toml,
)
from sm_tools.ci.core.proof_check import outputs, summary
from sm_tools.ci.shell.proof_check import check, proven
from sm_tools.shell.process import checked, git_out

IDENTITY = ("-c", "user.name=Proof", "-c", "user.email=proof@example.invalid")


def git(place: Path, *arguments: str, stdin: str | None = None) -> str:
    return git_out(*IDENTITY, *arguments, cwd=place, stdin=stdin).strip()


@pytest.fixture
def clone(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    origin = tmp_path / "origin.git"
    _ = git(tmp_path, "init", "-q", "--bare", "-b", "main", str(origin))
    work = tmp_path / "work"
    _ = git(tmp_path, "clone", "-q", str(origin), str(work))
    for path in INPUTS:
        (work / path).parent.mkdir(parents=True, exist_ok=True)
        _ = (work / path).write_text(f"{path}\n")
    commit(work, "main's tip")
    _ = git(work, "push", "-q", "origin", "HEAD:main")
    _ = git(work, "fetch", "-q", "origin")
    monkeypatch.chdir(work)
    monkeypatch.delenv("GITHUB_STEP_SUMMARY", raising=False)
    return work


def commit(work: Path, message: str, change: str = "") -> str:
    if change:
        _ = (work / "change.txt").write_text(change)
    _ = git(work, "add", "-A")
    _ = git(work, "commit", "-q", "--allow-empty", "-m", message)
    return git(work, "rev-parse", "HEAD")


def digests(work: Path, sha: str) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (
            path,
            hashlib.sha256(
                checked(("git", "show", f"{sha}:{path}"), cwd=work)
            ).hexdigest(),
        )
        for path in INPUTS
    )


def proof_of(
    work: Path,
    sha: str,
    base: str,
    jobs: tuple[str, ...] = JOBS,
    tree: str = "",
) -> Proof:
    return Proof(
        commit=sha,
        tree=tree or git(work, "rev-parse", f"{sha}^{{tree}}"),
        base=base,
        base_tree=git(work, "rev-parse", f"{base}^{{tree}}"),
        tools="digest",
        recorded="2026-11-29T05:00:00Z",
        inputs=digests(work, sha),
        jobs=FrozenOrderedDict((job, JobProof(1, "ok")) for job in jobs),
    )


def publish(work: Path, proof: Proof, source: str = "") -> None:
    blob = git(
        work, "hash-object", "-w", "--stdin", stdin=source or to_toml(proof)
    )
    tree = git(work, "mktree", stdin=f"100644 blob {blob}\tproof.toml\n")
    root = git(work, "commit-tree", tree, "-m", "proof")
    ref = PROOF_REF.format(sha=proof.commit)
    _ = git(work, "push", "-q", "origin", f"{root}:{ref}")
    _ = git(work, "update-ref", "-d", ref)


def main_tip(work: Path) -> str:
    return git(work, "rev-parse", "origin/main")


def test_no_proof_covers_nothing(clone: Path) -> None:
    head = commit(clone, "a change", "one")
    assert proven(head, main=False) == (FrozenList(), "no proof")


def test_a_proof_of_the_head_over_its_merge_base_covers_its_jobs(
    clone: Path,
) -> None:
    head = commit(clone, "a change", "one")
    publish(clone, proof_of(clone, head, main_tip(clone)))
    assert proven(head, main=False) == (JOBS, "proof accepted")


def test_a_proof_without_replay_leaves_replay_to_ci(clone: Path) -> None:
    head = commit(clone, "a change", "one")
    jobs = tuple(job for job in JOBS if job != "replay")
    publish(clone, proof_of(clone, head, main_tip(clone), jobs))
    assert proven(head, main=False)[0] == FrozenList(jobs)


def test_a_proof_of_another_tree_covers_nothing(clone: Path) -> None:
    head = commit(clone, "a change", "one")
    publish(clone, proof_of(clone, head, main_tip(clone), tree="0" * 40))
    assert proven(head, main=False)[0] == FrozenList()


def test_a_proof_with_other_input_bytes_covers_nothing(clone: Path) -> None:
    head = commit(clone, "a change", "one")
    proof = proof_of(clone, head, main_tip(clone))
    inputs = FrozenOrderedDict(
        (path, "f" * 64 if path == "Cargo.lock" else value)
        for path, value in proof.inputs.items()
    )
    publish(
        clone,
        Proof(
            proof.commit,
            proof.tree,
            proof.base,
            proof.base_tree,
            proof.tools,
            proof.recorded,
            inputs,
            proof.jobs,
        ),
    )
    assert proven(head, main=False)[0] == FrozenList()


def test_a_proof_over_another_base_covers_nothing(clone: Path) -> None:
    first = commit(clone, "lower", "one")
    head = commit(clone, "upper", "two")
    publish(clone, proof_of(clone, head, first))
    jobs, reason = proven(head, main=False)
    assert jobs == FrozenList()
    assert "not accepted" in reason


def test_a_stacked_proof_whose_lower_step_is_proved_covers_its_jobs(
    clone: Path,
) -> None:
    lower = commit(clone, "lower", "one")
    head = commit(clone, "upper", "two")
    publish(clone, proof_of(clone, lower, main_tip(clone)))
    publish(clone, proof_of(clone, head, lower))
    assert proven(head, main=False) == (JOBS, "proof accepted")


def test_a_stack_whose_lower_proof_is_of_another_tree_covers_nothing(
    clone: Path,
) -> None:
    lower = commit(clone, "lower", "one")
    head = commit(clone, "upper", "two")
    publish(clone, proof_of(clone, lower, main_tip(clone), tree="0" * 40))
    publish(clone, proof_of(clone, head, lower))
    assert proven(head, main=False)[0] == FrozenList()


def test_main_accepts_a_matching_proof_whatever_its_base(clone: Path) -> None:
    lower = commit(clone, "lower", "one")
    head = commit(clone, "upper", "two")
    publish(clone, proof_of(clone, head, lower))
    assert proven(head, main=True) == (JOBS, "proof accepted")


def test_an_unreadable_proof_covers_nothing(clone: Path) -> None:
    head = commit(clone, "a change", "one")
    publish(clone, proof_of(clone, head, main_tip(clone)), "version = 9\n")
    jobs, reason = proven(head, main=False)
    assert jobs == FrozenList()
    assert reason.startswith("proof:")


def test_the_outputs_name_every_job() -> None:
    assert outputs(FrozenList(("rules", "engine-size"))) == (
        "proven_rules=true\nproven_rust=false\nproven_python=false\n"
        "proven_adjusted=false\nproven_engine_size=true\nproven_replay=false\n"
        "proven_faults=false\n"
    )


def test_the_summary_names_what_ci_still_runs() -> None:
    assert summary("a" * 40, FrozenList(JOBS[:-1]), "why").endswith(
        "CI runs faults (why)"
    )


def test_check_prints_outputs_and_the_step_summary(
    clone: Path,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    head = commit(clone, "a change", "one")
    publish(clone, proof_of(clone, head, main_tip(clone)))
    step = tmp_path / "summary.md"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(step))
    assert check((head,)) == 0
    assert capsys.readouterr().out == outputs(JOBS)
    assert "CI runs none" in step.read_text()


def test_check_refuses_unknown_arguments() -> None:
    assert check(("a", "--other")) == 2
