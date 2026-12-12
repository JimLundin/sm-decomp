import os
import shutil
from importlib.resources import files
from os import getgid, getuid
from pathlib import Path
from shutil import copyfile, copytree, ignore_patterns, rmtree
from sys import base_prefix
from typing import Final, final
lazy from collections.abc import Mapping, Sequence

import msgspec
import std
import tree_sitter
import tree_sitter_rust
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record

from sm_tools.cleanroom.core.lanes import Refusal
from sm_tools.cleanroom.core.scan import Class, Finding, scan
from sm_tools.cleanroom.core.session import (
    BOX_ENVIRONMENT,
    BOX_SITE,
    CONTAINER,
    IMAGE,
    LAUNCHER,
    PROXIES,
    RUSTUP,
    SESSION_MODULE,
    SESSION_TRUSTED,
    SYSTEM,
    TOOLS,
    TRUSTED,
    closure,
    environment,
    group,
    mount,
    passwd,
    user,
)
from sm_tools.cleanroom.shell import box_relay
from sm_tools.cleanroom.shell.lane import (
    CleanroomError,
    accepted,
    read_text,
    refuse,
    resolved,
    write_text,
)
from sm_tools.cleanroom.shell.rules import LEXICON, load_lexicon

GIT_READ_ONLY: Final = FrozenList(("config", "info", "hooks"))
THIRD_PARTY: Final = FrozenList((msgspec, std, tree_sitter, tree_sitter_rust))
EXECUTABLE: Final = 0o755
PYCACHE: Final = "__pycache__"
PACKAGE: Final = "sm_tools"


@final
@record
class Mount:
    source: Path
    target: str
    writable: bool


@final
@record
class Sandbox:
    args: FrozenList[str]

    def mounted(self, mounts: Sequence[Mount]) -> Sandbox:
        added = FrozenList(
            part
            for found in mounts
            for part in accepted(
                mount(
                    str(resolved(found.source, what="nothing to mount at")),
                    target=found.target,
                    writable=found.writable,
                )
            )
        )
        return Sandbox(args=FrozenList((*self.args, *added)))

    def with_environment(self, values: Mapping[str, str]) -> Sandbox:
        return Sandbox(args=FrozenList((*self.args, *environment(values))))

    def command(self, name: str, *, argv: Sequence[str]) -> FrozenList[str]:
        return FrozenList(("docker", *self.args, "--name", name, IMAGE, *argv))


def which(name: str) -> Path:
    found = shutil.which(name)
    if found is None:
        message = f"{name} is not on the PATH"
        raise CleanroomError(message)
    return resolved(Path(found), what=name)


def rustup_home() -> Path:
    home = os.environ.get("RUSTUP_HOME")
    return Path(home) if home else Path.home() / ".rustup"


def proxies(cargo: Path) -> FrozenList[Mount]:
    if cargo.is_relative_to("/usr"):
        return FrozenList()
    return FrozenList(
        Mount(source=cargo, target=f"{TOOLS}/bin/{proxy}", writable=False)
        for proxy in PROXIES
    )


def bare(workdir: Path, *, repo: Path, lane: Path) -> Sandbox:
    uid, gid = getuid(), getgid()
    write_text(lane / "passwd", text=passwd(uid, gid=gid))
    write_text(lane / "group", text=group(gid))
    mounts = (
        *(
            Mount(source=Path(path), target=path, writable=False)
            for path in SYSTEM
        ),
        Mount(source=lane / "passwd", target="/etc/passwd", writable=False),
        Mount(source=lane / "group", target="/etc/group", writable=False),
        *(
            Mount(source=repo / path, target=f"{TOOLS}/{path}", writable=False)
            for path in TRUSTED
        ),
        Mount(source=rustup_home(), target=RUSTUP, writable=False),
        *proxies(which("cargo")),
    )
    cell = Sandbox(
        args=FrozenList((*CONTAINER, *user(uid, gid=gid, workdir=str(workdir))))
    )
    return cell.mounted(mounts).with_environment(BOX_ENVIRONMENT)


def plain_git_folder(export: Path, *, name: str) -> Mount:
    path = export / ".git" / name
    if path.is_symlink():
        message = f"{path} is a symlink"
        raise CleanroomError(message)
    return Mount(source=path, target=str(path), writable=False)


def new(export: Path, *, repo: Path, lane: Path) -> Sandbox:
    site = lane / "site"
    box_site(site, repo=repo)
    launcher = lane / "cleanroom"
    write_text(launcher, text=LAUNCHER)
    launcher.chmod(EXECUTABLE)
    mounts = (
        Mount(source=export, target=str(export), writable=True),
        *(plain_git_folder(export, name=name) for name in GIT_READ_ONLY),
        *(
            Mount(source=repo / path, target=f"{TOOLS}/{path}", writable=False)
            for path in SESSION_TRUSTED
        ),
        Mount(
            source=Path(base_prefix), target=f"{TOOLS}/python", writable=False
        ),
        Mount(source=site, target=BOX_SITE, writable=False),
        Mount(source=launcher, target=f"{TOOLS}/cleanroom", writable=False),
    )
    return bare(export, repo=repo, lane=lane).mounted(mounts)


def module_name(root: Path, *, path: Path) -> str:
    parts = path.relative_to(root.parent).with_suffix("").parts
    return ".".join(parts[:-1] if path.stem == "__init__" else parts)


def package_files(root: Path) -> FrozenOrderedDict[str, Path]:
    return FrozenOrderedDict(
        (module_name(root, path=path), path)
        for path in sorted(root.rglob("*.py"))
    )


def site_refusal(hits: str) -> Refusal | None:
    if not hits:
        return None
    return Refusal(
        text=f"the box's tools hold what the clean room hides:\n{hits}"
    )


def is_hit(found: Finding) -> bool:
    match found:
        case Finding(kind=Class.ADDRESS_FORM):
            return False
        case _:
            return True


def box_site(site: Path, *, repo: Path) -> None:
    rmtree(site, ignore_errors=True)
    for module in THIRD_PARTY:
        source = Path(str(module.__file__)).parent
        _ = copytree(
            source, site / source.name, ignore=ignore_patterns(PYCACHE)
        )
    root = Path(str(files(PACKAGE)))
    sources = package_files(root)
    texts = FrozenOrderedDict(
        (name, read_text(path)) for name, path in sources.items()
    )
    needed = closure(texts, entry=SESSION_MODULE)
    lexicon = load_lexicon(repo / LEXICON)
    hits = "".join(
        f"{found.text()}\n"
        for name in needed
        for found in scan(lexicon, path=name, src=texts.get(name, ""))
        if is_hit(found)
    )
    refuse(site_refusal(hits))
    for name in needed:
        path = sources.get(name, root)
        target = site / path.relative_to(root.parent)
        target.parent.mkdir(parents=True, exist_ok=True)
        _ = copyfile(path, target)


def image() -> None:
    if box_relay.image(IMAGE):
        message = f"docker couldn't make the box's image {IMAGE}"
        raise CleanroomError(message)
