import os
from hashlib import sha256
from os import getpid
from pathlib import Path
from shutil import copyfile, rmtree
from typing import Final, final
lazy from collections.abc import Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record

from sm_tools.cleanroom.core.admission import (
    CAPABILITY,
    DENY,
    LOCK,
    OWNERS,
    Commit,
    add_wrappers,
    area_refusal,
    cap_refusal,
    checkout_refusal,
    commit_refusals,
    commits_refusal,
    edges,
    errors,
    followed_lines,
    followed_message,
    history_refusal,
    lint_failure,
    mirror_cap,
    missing_rows,
    owner_line,
    refusal,
    refused,
    tree_entries,
    unextended,
)
from sm_tools.cleanroom.core.export import (
    CLEAN,
    PLAN,
    Role,
    area_crate,
    carried_files,
    entries,
)
from sm_tools.cleanroom.core.lanes import REFUSED, git_breach_refusal
from sm_tools.cleanroom.core.refusal import BRIEF, brief
from sm_tools.cleanroom.core.scan import added, utf8
from sm_tools.cleanroom.shell.export import (
    clean_crates,
    copy_files,
    manifest,
    vendor,
)
from sm_tools.cleanroom.shell.lane import (
    CleanroomError,
    Git,
    Lane,
    accepted,
    finished,
    git,
    git_breaches,
    host_git,
    output,
    read_text,
    refuse,
    repository,
    write_text,
)
from sm_tools.cleanroom.shell.rules import (
    LEXICON,
    check,
    deny,
    load_lexicon,
    load_policy,
)
from sm_tools.cleanroom.shell.sandbox import Mount, bare, image
from sm_tools.cleanroom.shell.session import manifests
from sm_tools.shell.repository_data import model_crates

MIRROR_MAX_MB: Final = "1024"


@final
@record
class Mirror:
    path: Path

    @property
    def git(self) -> Git:
        return git(self.path)

    def lines(self, *args: str) -> FrozenList[str]:
        return FrozenList(self.git(*args).splitlines())

    def blob(self, identity: str) -> bytes:
        done = self.git.raw("cat-file", "blob", identity)
        if done.status:
            message = f"can't read {identity}"
            raise CleanroomError(message)
        return done.stdout

    def show(self, revision: str, *, path: str) -> str | None:
        done = self.git.raw("cat-file", "blob", f"{revision}:{path}")
        return None if done.status else utf8(done.stdout)


def size(directory: Path) -> int:
    return sum(
        path.stat().st_size for path in directory.rglob("*") if path.is_file()
    )


def main_ref(git_dir: Path) -> str:
    try:
        return (git_dir / "refs/heads/main").read_text(encoding="utf-8").strip()
    except OSError as error:
        message = f"{git_dir} has no main branch"
        raise CleanroomError(message) from error


def mirror_of(lane: Lane, *, at: Path, max_mb: int) -> Mirror:
    src = lane.export / ".git"
    refuse(git_breach_refusal("\n".join(git_breaches(lane))))
    refuse(
        cap_refusal(
            str(src / "objects"), size=size(src / "objects"), max_mb=max_mb
        )
    )
    _ = git(Path())("init", "-q", "--bare", "--template=", str(at))
    copy_files(src / "objects", target=at / "objects")
    mirror = Mirror(path=at)
    _ = mirror.git("update-ref", "refs/heads/main", main_ref(src))
    _ = mirror.git("symbolic-ref", "HEAD", "refs/heads/main")
    return mirror


def unpack(
    mirror: Mirror, *, revision: str, paths: Sequence[str], dest: Path
) -> None:
    listing = mirror.git("ls-tree", "-r", "-z", revision, "--", *paths)
    for entry in accepted(tree_entries(listing, revision=revision)):
        target = dest / entry.path
        target.parent.mkdir(parents=True, exist_ok=True)
        _ = target.write_bytes(mirror.blob(entry.object))


@final
@record
class Import:
    repo: Path
    domain: str
    crates: FrozenList[str]
    mirror: Mirror
    root: str

    @property
    def git(self) -> Git:
        return host_git(self.repo)

    def head(self) -> str:
        return self.git("rev-parse", "HEAD").strip()

    def reset(self, before: str) -> None:
        _ = self.git("reset", "-q", "--hard", before)


def run(name: str) -> tuple[str, bool]:
    repo = repository()
    lane = Lane.of(name)
    try:
        return run_at(repo, lane=lane, name=name)
    except CleanroomError as error:
        raise CleanroomError(
            with_brief(repo, lane=lane, name=name, refused_text=str(error))
        ) from error


def with_brief(repo: Path, *, lane: Lane, name: str, refused_text: str) -> str:
    if not refused_text.endswith(REFUSED):
        return refused_text
    exported = (
        lane.export_root.read_text(encoding="utf-8")
        if lane.export_root.is_file()
        else ""
    )
    head = (
        host_git(repo)
        .raw("rev-parse", "--short", "HEAD")
        .stdout.decode()
        .strip()
    )
    path = lane.dir / BRIEF
    try:
        write_text(
            path,
            text=brief(
                name,
                export_commit=exported.strip(),
                head=head,
                refused=refused_text,
            ),
        )
    except OSError as error:
        return f"{refused_text}\nno refusal brief: {path}: {error}"
    return f"{refused_text}\nrefusal brief: {path}"


def run_at(repo: Path, *, lane: Lane, name: str) -> tuple[str, bool]:
    host = host_git(repo)
    refuse(
        checkout_refusal(
            host("branch", "--show-current"),
            dirty=host("status", "--porcelain", "--untracked-files=no"),
        )
    )
    scratch = lane.dir / "import"
    rmtree(scratch, ignore_errors=True)
    scratch.mkdir(parents=True)
    try:
        return imported(repo, lane=lane, name=name, scratch=scratch)
    finally:
        rmtree(scratch, ignore_errors=True)


def imported(
    repo: Path, *, lane: Lane, name: str, scratch: Path
) -> tuple[str, bool]:
    max_mb = accepted(
        mirror_cap(os.environ.get("CLEANROOM_MIRROR_MAX_MB", MIRROR_MAX_MB))
    )
    mirror = mirror_of(lane, at=scratch / "export.git", max_mb=max_mb)
    exported = read_text(lane.export_root).strip()
    refuse(
        history_refusal(
            mirror.lines("rev-list", "--max-parents=0", "main"),
            exported=exported,
        )
    )
    area = accepted(area_crate(model_crates(repo / PLAN), domain=name))
    crates = clean_crates(repo)
    refuse(area_refusal(name, area=area, crates=crates))
    found = Import(
        repo=repo, domain=name, crates=crates, mirror=mirror, root=exported
    )
    listed, count = commits(found)
    ruled = rules(found, head=scratch / "head", out=listed)
    named = names(found, out=ruled)
    return apply(found, scratch=scratch, count=count, out=named)


def commit_of(mirror: Mirror, *, identity: str) -> Commit:
    return Commit(
        short=identity[:9],
        subject=mirror.git("log", "-1", "--format=%s", identity),
        raw=mirror.lines(
            "diff-tree",
            "-r",
            "--no-commit-id",
            "--no-renames",
            "--raw",
            identity,
        ),
        role=mirror.git(
            "log", "-1", "--format=%(trailers:key=Role,valueonly)", identity
        ),
    )


def commits(found: Import) -> tuple[str, int]:
    mirror = found.mirror
    listed = mirror.lines("rev-list", "--reverse", f"{found.root}..main")
    refuse(
        commits_refusal(
            mirror.git("rev-list", "--merges", "main"), listed=listed
        )
    )
    lines = commit_refusals(
        FrozenList(commit_of(mirror, identity=identity) for identity in listed),
        crates=found.crates,
    )
    out = "".join(f"{line}\n" for line in lines)
    refuse(
        refusal(out, why="a commit reaches outside the clean crates")
        if lines
        else None
    )
    return out, len(listed)


def rules(found: Import, *, head: Path, out: str) -> str:
    unpack(found.mirror, revision="main", paths=("crates",), dest=head)
    _ = copyfile(found.repo / "Cargo.toml", head / "Cargo.toml")
    findings = check(head, policy=load_policy(found.repo))
    said = out + "".join(f"{finding.text()}\n" for finding in findings)
    refuse(
        refusal(said, why=f"the code rules refuse {len(findings)} things")
        if findings
        else None
    )
    return f"{said}import: the code rules pass\n"


def names(found: Import, *, out: str) -> str:
    lexicon = load_lexicon(found.repo / LEXICON)
    mirror = found.mirror
    changed = mirror.lines(
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=d",
        found.root,
        "main",
        "--",
        CLEAN,
    )
    hits = FrozenList(
        hit
        for path in changed
        for hit in added(
            lexicon,
            path=path,
            start=mirror.show(found.root, path=path),
            head=mirror.show("main", path=path) or "",
        )
    )
    said = out + "".join(f"scan: {hit.text()}\n" for hit in hits)
    refuse(
        refusal(
            said,
            why=f"the clean-room scan finds {len(hits)} hits the export's start doesn't hold",
        )
        if hits
        else None
    )
    return f"{said}import: the clean-room scan finds nothing new in {len(changed)} changed files\n"


def owners(found: Import) -> str:
    spec = f"docs/behaviours/{found.domain}.md"
    text = read_text(found.repo / spec)
    owned = (found.repo / OWNERS / f"{found.domain}.toml").exists()
    return owner_line(found.domain, spec=text, owned=owned)


def apply(
    found: Import, *, scratch: Path, count: int, out: str
) -> tuple[str, bool]:
    before = found.head()
    owned = out + owners(found)
    patches = found.mirror.git.bytes(
        "format-patch",
        "--no-textconv",
        "--no-ext-diff",
        "--stdout",
        f"{found.root}..main",
    )
    applied = found.git.raw(
        "am", "-q", "--3way", f"--include={CLEAN}/*", stdin=patches
    )
    if applied.status:
        _ = found.git.raw("am", "--abort")
        message = f"{owned}a patch didn't apply; the branch is at {before}"
        raise CleanroomError(message)
    checked_branch(found, before=before, out=owned)
    done = owned + followed(found, before=before, out=owned)
    return clippy(found, scratch=scratch, before=before, count=count, out=done)


def checked_branch(found: Import, *, before: str, out: str) -> None:
    outside = FrozenList(
        path
        for path in found.git(
            "diff", "--name-only", before, "HEAD"
        ).splitlines()
        if refused(path, crates=found.crates) is not None
    )
    findings = check(found.repo, policy=load_policy(found.repo))
    if not outside and not findings:
        return
    found.reset(before)
    refuse(
        lint_failure(
            out,
            findings=FrozenList(f.text() for f in findings),
            outside=outside,
        )
    )


def followed(found: Import, *, before: str, out: str) -> str:
    try:
        return follow_manifests(found)
    except CleanroomError as error:
        found.reset(before)
        message = f"{out}{error}{REFUSED}"
        raise CleanroomError(message) from error


def follow_manifests(found: Import) -> str:
    _ = output(
        ("cargo", "metadata", "-q", "--offline", "--format-version", "1"),
        cwd=found.repo,
    )
    wanted = edges(manifests(found.repo))
    path = found.repo / DENY
    missing = accepted(missing_rows(deny(path), wanted=wanted))
    if missing:
        write_text(
            path, text=accepted(add_wrappers(read_text(path), missing=missing))
        )
        refuse(unextended(accepted(missing_rows(deny(path), wanted=wanted))))
    if not found.git("status", "--porcelain", "--", DENY, LOCK).strip():
        return ""
    _ = found.git("add", "--", DENY, LOCK)
    _ = found.git("commit", "-q", "-m", followed_message(found.domain))
    return followed_lines(missing)


def candidate(found: Import, *, directory: Path) -> FrozenList[str]:
    head = found.head()
    branch = Mirror(path=found.repo)
    unpack(branch, revision=head, paths=(CLEAN,), dest=directory)
    packages = clean_crates(directory)
    roots = FrozenList(
        root for root in entries(Role.IMPLEMENTER) if root != CLEAN
    )
    if carried := carried_files(
        branch.git("ls-tree", "-r", "-z", "--name-only", head, "--", *roots)
    ):
        unpack(branch, revision=head, paths=carried, dest=directory)
    manifest(found.repo, commit=head, members=packages, dest=directory)
    vendor(found.repo, commit=head, dest=directory)
    return packages


def cargo_boxed(
    found: Import,
    *,
    scratch: Path,
    step: str,
    values: Mapping[str, str],
    args: Sequence[str],
) -> tuple[int, str]:
    candidate_dir, target = scratch / "candidate", scratch / "target"
    target.mkdir(parents=True, exist_ok=True)
    cell = (
        bare(candidate_dir, repo=found.repo, lane=scratch)
        .mounted((
            Mount(
                source=candidate_dir, target=str(candidate_dir), writable=False
            ),
            Mount(source=target, target=str(target), writable=True),
        ))
        .with_environment(
            FrozenOrderedDict({"CARGO_TARGET_DIR": str(target), **values})
        )
    )
    digest = sha256(str(scratch).encode()).hexdigest()[:16]
    name = f"cleanroom-import-{getpid()}-{digest}-{step}"
    done = finished(cell.command(name, argv=("cargo", *args)))
    return done.status, done.stderr.decode("utf-8", errors="replace")


def stopped(
    found: Import, *, before: str, out: str, error: object
) -> CleanroomError:
    found.reset(before)
    return CleanroomError(
        f"{out}the box couldn't lint the export's crates: {error}{REFUSED}"
    )


def prepared(
    found: Import, *, scratch: Path, before: str, out: str
) -> FrozenList[str]:
    try:
        image()
        return candidate(found, directory=scratch / "candidate")
    except CleanroomError as error:
        raise stopped(found, before=before, out=out, error=error) from error


@final
@record
class CargoStep:
    label: str
    values: Mapping[str, str]
    args: Sequence[str]


def boxed(
    found: Import, *, scratch: Path, before: str, out: str, step: CargoStep
) -> tuple[int, str]:
    try:
        return cargo_boxed(
            found,
            scratch=scratch,
            step=step.label,
            values=step.values,
            args=step.args,
        )
    except CleanroomError as error:
        raise stopped(found, before=before, out=out, error=error) from error


def clippy(
    found: Import, *, scratch: Path, before: str, count: int, out: str
) -> tuple[str, bool]:
    packages = prepared(found, scratch=scratch, before=before, out=out)
    every = FrozenList(part for package in packages for part in ("-p", package))
    conf = str(scratch / "candidate" / CLEAN)
    capability = boxed(
        found,
        scratch=scratch,
        before=before,
        out=out,
        step=CargoStep(
            label="capability",
            values=FrozenOrderedDict({"CLIPPY_CONF_DIR": conf}),
            args=(
                "clippy",
                "--frozen",
                *every,
                "--all-targets",
                "--no-deps",
                "--",
                *CAPABILITY,
            ),
        ),
    )
    capable(found, before=before, out=out, capability=capability)
    status, stderr = boxed(
        found,
        scratch=scratch,
        before=before,
        out=out,
        step=CargoStep(
            label="lint",
            values=FrozenOrderedDict(),
            args=(
                "clippy",
                "--frozen",
                "--keep-going",
                "--all-targets",
                "--no-deps",
                *every,
                "--",
                "-D",
                "warnings",
            ),
        ),
    )
    applied = f"{before[:9]}..{found.head()[:9]}"
    if status:
        return (
            f"{out}IMPORT CLIPPY FAIL\n{errors(stderr)}the patches are applied ({applied}): commit a mechanical fix as the root, or git reset --hard {before} and send the change back\n",
            True,
        )
    return f"{out}IMPORT OK {count} commits, {applied}\n", False


def capable(
    found: Import, *, before: str, out: str, capability: tuple[int, str]
) -> None:
    status, stderr = capability
    if status:
        found.reset(before)
        message = (
            f"{out}{errors(stderr)}the capability rule refused the export's "
            f"crates{REFUSED}"
        )
        raise CleanroomError(message)
