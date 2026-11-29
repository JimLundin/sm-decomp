import hashlib
import os
import sys
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.proof import (
    INPUTS,
    JOBS,
    PROOF_FILE,
    PROOF_REF,
    Proof,
    ProofError,
    from_toml,
    lacking,
)
from sm_tools.ci.core.proof_check import (
    DEPTH,
    USAGE,
    Head,
    described,
    matches,
    outputs,
    summary,
)
from sm_tools.shell.process import git, run


def remote() -> str:
    return os.environ.get("SM_PROOF_REMOTE") or "origin"


def main_ref() -> str:
    return os.environ.get("SM_PROOF_MAIN") or "origin/main"


def proof_at(sha: str) -> Proof | str:
    ref = PROOF_REF.format(sha=sha)
    if git("fetch", "-q", "--no-tags", remote(), f"+{ref}:{ref}").returncode:
        return "no proof"
    shown = git("show", f"{ref}:{PROOF_FILE}")
    if shown.returncode:
        return f"{ref} holds no {PROOF_FILE}"
    try:
        return from_toml(shown.stdout)
    except ProofError as error:
        return str(error)


def digest(sha: str, path: str) -> str:
    shown = run(("git", "show", f"{sha}:{path}"))
    return hashlib.sha256(shown.stdout).hexdigest() if not shown.status else ""


def head(sha: str) -> Head:
    merge_base = git("merge-base", sha, main_ref())
    return Head(
        tree=git("rev-parse", f"{sha}^{{tree}}").stdout.strip(),
        inputs=FrozenOrderedDict((path, digest(sha, path)) for path in INPUTS),
        merge_base=merge_base.stdout.strip()
        if not merge_base.returncode
        else "",
    )


def ancestor(older: str, newer: str) -> bool:
    return not git("merge-base", "--is-ancestor", older, newer).returncode


def accepted_base(proof: Proof, sha: str, at: Head, depth: int) -> bool:
    if proof.base == at.merge_base:
        return True
    if depth <= 0 or not ancestor(proof.base, sha):
        return False
    lower = proof_at(proof.base)
    return (
        isinstance(lower, Proof)
        and matches(lower, head(proof.base))
        and accepted_base(lower, proof.base, head(proof.base), depth - 1)
    )


def proven(sha: str, *, main: bool) -> tuple[FrozenList[str], str]:
    proof = proof_at(sha)
    if not isinstance(proof, Proof):
        return FrozenList(), proof
    at = head(sha)
    if not matches(proof, at):
        return FrozenList(), "the proof is of another tree or other inputs"
    if not main and not accepted_base(proof, sha, at, DEPTH):
        return (
            FrozenList(),
            f"the proof's base {proof.base[:9]} is not accepted",
        )
    missing = lacking(
        proof, tree=at.tree, base=proof.base, inputs=at.inputs, started=JOBS
    )
    return FrozenList(
        job for job in JOBS if job not in missing
    ), "proof accepted"


def check(arguments: Sequence[str]) -> int:
    match tuple(arguments):
        case (sha,):
            jobs, reason = proven(sha, main=False)
        case (sha, "--main"):
            jobs, reason = proven(sha, main=True)
        case (sha, "--describe"):
            proof = proof_at(sha)
            print(described(proof) if isinstance(proof, Proof) else proof)
            return 0
        case _:
            print(USAGE, file=sys.stderr)
            return 2
    print(outputs(jobs), end="")
    line = summary(sha, jobs, reason)
    print(line, file=sys.stderr)
    if place := os.environ.get("GITHUB_STEP_SUMMARY"):
        with Path(place).open("a", encoding="utf-8") as written:
            _ = written.write(line + "\n")
    return 0


def main() -> int:
    return check(sys.argv[1:])
