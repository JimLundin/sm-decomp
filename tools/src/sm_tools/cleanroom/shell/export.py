from os import scandir
from pathlib import Path
from shutil import copyfile
from typing import assert_never
lazy from collections.abc import Container, Sequence

from std.collections import FrozenList
lazy from std.collections import OrderedCollection

from sm_tools.cleanroom.core.export import (
    ALLOWED_DEPS,
    CLEAN,
    IGNORED,
    PLAN,
    Export,
    ReviewCrate,
    Role,
    Source,
    absent_area,
    carried_files,
    cleanroom_md,
    entries,
    exported_manifest,
    housed_area,
    lane_name,
    left_out,
    missing_root,
    review_refusal,
    reviewed_crates,
    vendor_config,
    vendored,
)
from sm_tools.cleanroom.core.scan import scan
from sm_tools.cleanroom.shell.lane import (
    CleanroomError,
    Kind,
    Lane,
    accepted,
    finished,
    git,
    host_git,
    output,
    read_text,
    refuse,
    repository,
    walked,
    write_text,
)
from sm_tools.cleanroom.shell.rules import LEXICON, decoded, load_lexicon
from sm_tools.repository.core.cargo_manifest import exported_workspace
from sm_tools.shell.repository_data import plan_crates


def scan_text(repo: Path, *, name: str, text: str) -> str:
    lexicon = load_lexicon(repo / LEXICON)
    return "".join(
        f"{found.text()}\n" for found in scan(lexicon, path=name, src=text)
    )


def checked_brief(repo: Path, *, brief: Path) -> str:
    text = read_text(brief)
    if hits := scan_text(repo, name=str(brief), text=text):
        message = f"the brief names what the clean room hides:\n{hits}"
        raise CleanroomError(message)
    return text


def area_of(repo: Path, *, commit: str, domain: str) -> str:
    plan = host_git(repo).bytes("show", f"{commit}:{PLAN}")
    krate = accepted(housed_area(plan_crates(PLAN, plan), domain=domain))
    manifest = f"{CLEAN}/{krate}/Cargo.toml"
    listed = host_git(repo)("ls-tree", "--name-only", commit, "--", manifest)
    refuse(absent_area(krate, domain=domain, commit=commit, listed=listed))
    return krate


def clean_crates(root: Path) -> FrozenList[str]:
    return FrozenList(
        sorted(
            entry.name
            for entry in (root / CLEAN).iterdir()
            if (entry / "Cargo.toml").is_file()
        )
    )


def copy(repo: Path, *, commit: str, roots: Sequence[str], dest: Path) -> None:
    listing = host_git(repo)(
        "ls-tree", "-r", "-z", "--name-only", commit, "--", *roots
    )
    files = carried_files(listing)
    refuse(missing_root(roots, files=files, commit=commit))
    archive = host_git(repo).bytes(
        "archive", "--format=tar", commit, "--", *files
    )
    unpacked = finished(("tar", "-x", "-m", "-C", str(dest)), stdin=archive)
    if unpacked.status:
        message = f"git archive of {commit} didn't unpack"
        raise CleanroomError(message)


def manifest(
    repo: Path, *, commit: str, members: Sequence[str], dest: Path
) -> None:
    shown = host_git(repo)
    root = shown("show", f"{commit}:Cargo.toml")
    workspace = decoded(
        Path("Cargo.toml"), decode=exported_workspace, text=root
    )
    approved = shown("show", f"{commit}:{ALLOWED_DEPS}")
    text = accepted(
        exported_manifest(workspace, approved=approved, members=members)
    )
    write_text(dest / "Cargo.toml", text=text)


def vendor(repo: Path, *, commit: str, dest: Path) -> None:
    lock = host_git(repo)("show", f"{commit}:Cargo.lock")
    write_text(dest / "Cargo.lock", text=lock)
    _ = output(("cargo", "metadata", "-q", "--format-version", "1"), cwd=dest)
    if vendored(lock):
        _ = output(
            ("cargo", "vendor", "-q", "--locked", "vendor/crates-io"), cwd=dest
        )
    write_text(dest / ".cargo/config.toml", text=vendor_config(lock))


def workspace(repo: Path, *, commit: str, dest: Path) -> None:
    manifest(repo, commit=commit, members=clean_crates(dest), dest=dest)
    write_text(dest / ".gitignore", text=IGNORED)
    vendor(repo, commit=commit, dest=dest)


def init(export: Path) -> None:
    exported = git(export)
    _ = exported("init", "-q", "--template=", "-b", "main")
    for folder in ("info", "hooks"):
        (export / ".git" / folder).mkdir(parents=True, exist_ok=True)
    _ = exported("config", "gc.auto", "0")
    _ = exported("config", "maintenance.auto", "false")


def copy_files(source: Path, *, target: Path) -> None:
    target.mkdir(parents=True, exist_ok=True)
    for entry in scandir(source):
        match (
            entry.is_dir(follow_symlinks=False),
            entry.is_file(follow_symlinks=False),
        ):
            case True, _:
                copy_files(Path(entry.path), target=target / entry.name)
            case _, True:
                _ = copyfile(entry.path, target / entry.name)
            case _:
                message = f"{entry.path} is not a file or folder"
                raise CleanroomError(message)


def baseline(lane: Lane) -> None:
    _ = git(Path())("init", "-q", "--bare", "--template=", str(lane.baseline))
    copy_files(lane.export / ".git/objects", target=lane.baseline / "objects")


def rust_file(path: Path, *, kind: Kind) -> bool:
    return kind is Kind.FILE and path.suffix == ".rs"


def rust_files(directory: Path) -> FrozenList[Path]:
    found = walked(directory) if directory.is_dir() else ()
    return FrozenList(
        path for path, kind in found if rust_file(path, kind=kind)
    )


def sources(directory: Path) -> FrozenList[Source]:
    return FrozenList(
        Source(
            path=path.relative_to(directory).as_posix(), text=read_text(path)
        )
        for path in rust_files(directory)
    )


def review_crate(krate: Path, *, reviewed: Container[str]) -> ReviewCrate:
    manifest_path = krate / "Cargo.toml"
    return ReviewCrate(
        shown=str(krate),
        under_review=krate.name in reviewed,
        manifest=manifest_path.read_text(encoding="utf-8")
        if manifest_path.is_file()
        else "",
        src=sources(krate / "src"),
        tests=sources(krate / "tests"),
    )


def write(export: Export, *, brief: Path) -> str:
    repo = repository()
    lane = Lane.of(lane_name(export.domain, role=export.role))
    text = checked_brief(repo, brief=brief)
    commit = host_git(repo)(
        "rev-parse", "--verify", f"{export.commit}^{{commit}}"
    ).strip()
    area = area_of(repo, commit=commit, domain=export.domain)
    reviewed = reviewed_crates(text)
    refuse(review_refusal(export.role, reviewed=reviewed))
    fresh(lane)
    write_text(lane.brief, text=text)
    copy(repo, commit=commit, roots=entries(export.role), dest=lane.export)
    workspace(repo, commit=commit, dest=lane.export)
    finish_role(export, dest=lane.export, area=area, reviewed=reviewed)
    commit_export(export.domain, lane=lane)
    return f"EXPORT OK {export.domain} from {commit[:9]} into {lane.export}\n"


def fresh(lane: Lane) -> None:
    if lane.export.exists() or lane.dir.exists():
        message = f"{lane.export} or {lane.dir} exists; remove them or choose another name"
        raise CleanroomError(message)
    lane.export.mkdir(parents=True)
    lane.dir.mkdir(parents=True)


def finish_role(
    export: Export, *, dest: Path, area: str, reviewed: OrderedCollection[str]
) -> None:
    match export.role:
        case Role.REVIEWER:
            leave_out(dest, reviewed=reviewed)
        case Role.IMPLEMENTER:
            write_text(
                dest / "CLEANROOM.md",
                text=cleanroom_md(export.domain, area=area),
            )
        case _:
            assert_never(export.role)


def leave_out(dest: Path, *, reviewed: OrderedCollection[str]) -> None:
    for krate in sorted((dest / CLEAN).iterdir()):
        found = accepted(left_out(review_crate(krate, reviewed=reviewed)))
        for path in found:
            (krate / path).unlink()


def commit_export(domain: str, *, lane: Lane) -> None:
    init(lane.export)
    lane.record_git()
    exported = git(lane.export)
    _ = exported("add", "-A")
    _ = exported("commit", "-q", "-m", f"Clean-room export: {domain}")
    write_text(lane.export_root, text=exported("rev-parse", "HEAD"))
    baseline(lane)
