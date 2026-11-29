from dataclasses import dataclass
lazy from collections.abc import Mapping, Sequence

from ordered import FrozenList

from sm_tools.ci.core.proof import JOBS, Proof

USAGE = """usage: proof-check SHA [--main | --describe]

Reads the local proof published at refs/proof/SHA and prints, for GITHUB_OUTPUT, proven_JOB=true
for each CI job the proof covers and proven_JOB=false for the rest, then a summary line on stderr.
A pull request passes its head's SHA; the proof covers its jobs when it is of SHA's tree and input
bytes, over SHA's merge base with main, or over an ancestor of SHA whose own proof is accepted
(at most 8 deep). With --main (a push to main) the tree and inputs alone decide, since the
landing's pull request already accepted the base. With --describe it prints the proof's commit,
recording time and tools for the step summary. No proof, or one it can't read, covers nothing;
proof-check exits 0 either way, so CI runs what it would have run.

Environment: SM_PROOF_REMOTE (default origin) and SM_PROOF_MAIN (default origin/main)."""
DEPTH = 8


@dataclass(frozen=True, slots=True)
class Head:
    tree: str
    inputs: Mapping[str, str]
    merge_base: str


def matches(proof: Proof, head: Head) -> bool:
    return proof.tree == head.tree and all(
        proof.inputs.get(path) == digest for path, digest in head.inputs.items()
    )


def output_name(job: str) -> str:
    return "proven_" + job.replace("-", "_")


def outputs(proven: Sequence[str]) -> str:
    return "".join(
        f"{output_name(job)}={'true' if job in proven else 'false'}\n"
        for job in JOBS
    )


def summary(sha: str, proven: Sequence[str], reason: str) -> str:
    covered = ", ".join(proven) if proven else "nothing"
    runs = FrozenList(job for job in JOBS if job not in proven)
    left = ", ".join(runs) if runs else "none"
    return f"proof {sha[:9]}: covers {covered}; CI runs {left} ({reason})"


def described(proof: Proof) -> str:
    return (
        f"local proof of {proof.commit[:9]}, recorded {proof.recorded},"
        f" tools {proof.tools[:12]}, jobs {', '.join(proof.jobs) or 'none'}"
    )
