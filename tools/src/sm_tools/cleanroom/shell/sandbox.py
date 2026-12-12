import os
import shutil
import sys
from dataclasses import dataclass
from pathlib import Path
lazy from collections.abc import Mapping, Sequence

import msgspec
import ordered
import tree_sitter
import tree_sitter_rust
from ordered.types import FrozenList, FrozenOrderedDict

import sm_tools
from sm_tools.cleanroom.core.lanes import Refusal
from sm_tools.cleanroom.core.scan import Class, scan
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

GIT_READ_ONLY = FrozenList(("config", "info", "hooks"))
THIRD_PARTY = FrozenList((msgspec, ordered, tree_sitter, tree_sitter_rust))
EXECUTABLE = 0o755
PYCACHE = "__pycache__"

type Mount = tuple[Path, str, bool]


@dataclass(frozen=True, slots=True)
class Sandbox:
    args: FrozenList[str]

    def mounted(self, mounts: Sequence[Mount]) -> Sandbox:
        added = FrozenList(
            part
            for source, target, writable in mounts
            for part in accepted(
                mount(
                    str(resolved(source, "nothing to mount at")),
                    target,
                    writable=writable,
                )
            )
        )
        return Sandbox(FrozenList((*self.args, *added)))

    def with_environment(self, values: Mapping[str, str]) -> Sandbox:
        return Sandbox(FrozenList((*self.args, *environment(values))))

    def command(self, name: str, argv: Sequence[str]) -> FrozenList[str]:
        return FrozenList(("docker", *self.args, "--name", name, IMAGE, *argv))


def which(name: str) -> Path:
    found = shutil.which(name)
    if found is None:
        message = f"{name} is not on the PATH"
        raise CleanroomError(message)
    return resolved(Path(found), name)


def rustup_home() -> Path:
    home = os.environ.get("RUSTUP_HOME")
    return Path(home) if home else Path.home() / ".rustup"


def proxies(cargo: Path) -> FrozenList[Mount]:
    if cargo.is_relative_to("/usr"):
        return FrozenList()
    return FrozenList(
        (cargo, f"{TOOLS}/bin/{proxy}", False) for proxy in PROXIES
    )


def bare(workdir: Path, repo: Path, lane: Path) -> Sandbox:
    uid, gid = os.getuid(), os.getgid()
    write_text(lane / "passwd", passwd(uid, gid))
    write_text(lane / "group", group(gid))
    mounts = (
        *((Path(path), path, False) for path in SYSTEM),
        (lane / "passwd", "/etc/passwd", False),
        (lane / "group", "/etc/group", False),
        *((repo / path, f"{TOOLS}/{path}", False) for path in TRUSTED),
        (rustup_home(), RUSTUP, False),
        *proxies(which("cargo")),
    )
    cell = Sandbox(FrozenList((*CONTAINER, *user(uid, gid, str(workdir)))))
    return cell.mounted(mounts).with_environment(BOX_ENVIRONMENT)


def plain_git_folder(export: Path, name: str) -> Mount:
    path = export / ".git" / name
    if path.is_symlink():
        message = f"{path} is a symlink"
        raise CleanroomError(message)
    return path, str(path), False


def new(export: Path, repo: Path, lane: Path) -> Sandbox:
    site = lane / "site"
    box_site(site, repo)
    launcher = lane / "cleanroom"
    write_text(launcher, LAUNCHER)
    launcher.chmod(EXECUTABLE)
    mounts = (
        (export, str(export), True),
        *(plain_git_folder(export, name) for name in GIT_READ_ONLY),
        *((repo / path, f"{TOOLS}/{path}", False) for path in SESSION_TRUSTED),
        (Path(sys.base_prefix), f"{TOOLS}/python", False),
        (site, BOX_SITE, False),
        (launcher, f"{TOOLS}/cleanroom", False),
    )
    return bare(export, repo, lane).mounted(mounts)


def module_name(root: Path, path: Path) -> str:
    parts = path.relative_to(root.parent).with_suffix("").parts
    return ".".join(parts[:-1] if path.stem == "__init__" else parts)


def package_files(root: Path) -> FrozenOrderedDict[str, Path]:
    return FrozenOrderedDict(
        (module_name(root, path), path) for path in sorted(root.rglob("*.py"))
    )


def site_refusal(hits: str) -> Refusal | None:
    if not hits:
        return None
    return Refusal(f"the box's tools hold what the clean room hides:\n{hits}")


def box_site(site: Path, repo: Path) -> None:
    shutil.rmtree(site, ignore_errors=True)
    for module in THIRD_PARTY:
        source = Path(str(module.__file__)).parent
        _ = shutil.copytree(
            source, site / source.name, ignore=shutil.ignore_patterns(PYCACHE)
        )
    root = Path(str(sm_tools.__file__)).parent
    files = package_files(root)
    texts = FrozenOrderedDict(
        (name, read_text(path)) for name, path in files.items()
    )
    needed = closure(texts, SESSION_MODULE)
    lexicon = load_lexicon(repo / LEXICON)
    hits = "".join(
        f"{found.text()}\n"
        for name in needed
        for found in scan(lexicon, name, texts.get(name, ""))
        if found.kind is not Class.ADDRESS_FORM
    )
    refuse(site_refusal(hits))
    for name in needed:
        path = files.get(name, root)
        target = site / path.relative_to(root.parent)
        target.parent.mkdir(parents=True, exist_ok=True)
        _ = shutil.copyfile(path, target)


def image() -> None:
    if box_relay.image(IMAGE):
        message = f"docker couldn't make the box's image {IMAGE}"
        raise CleanroomError(message)
