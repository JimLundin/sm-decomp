import argparse
import fcntl
import hashlib
import lzma
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path
lazy from collections.abc import Callable, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.replay_data import (
    ASSET,
    ASSET_HELP,
    CHECK_HELP,
    DESCRIPTION,
    FETCH_HELP,
    INSTALLED,
    PACK_HELP,
    PARTS,
    PINS,
    PLAIN,
    ROM_LINK,
    ROM_SHA256,
    ROW_INDEX,
    SEALED_HELP,
    Pins,
    asset_name,
    asset_refusal,
    decrypting,
    downloading,
    encrypting,
    no_rom,
    not_the_rom,
    other_format,
    packed,
    passphrase,
    stale,
    stamp,
    unsafe_member,
    unsealing,
    witness,
)
from sm_tools.lane.shell.scratch import scratch
from sm_tools.shell.checkout import ROOT


class Arguments(argparse.Namespace):
    command: str = ""
    rom: Path = Path()
    destination: Path = Path()
    asset: Path | None = None
    sealed_rom: Path | None = None
    source: Path = Path()
    out: Path = Path()


def sha256(path: Path) -> str:
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def required(name: str) -> str:
    match os.environ.get(name):
        case str() as value:
            return value
        case _:
            raise KeyError(name)


def cipher_env(rom: Path, pin: str = ROM_SHA256) -> dict[str, str]:
    try:
        key = passphrase(rom.read_bytes(), pin)
    except ValueError:
        raise SystemExit(not_the_rom(str(rom))) from None
    return {"PATH": required("PATH"), "SM_SEED_PASSPHRASE": key}


def first_line(text: str) -> str:
    head, _, _ = text.partition("\n")
    return head


def normalized(info: tarfile.TarInfo) -> tarfile.TarInfo:
    return info.replace(
        mtime=0,
        uid=0,
        gid=0,
        uname="",
        gname="",
        mode=0o755 if info.isdir() else 0o644,
        deep=False,
    )


def run(command: Sequence[str], env: Mapping[str, str]) -> None:
    _ = subprocess.run(command, env=env, check=True)


def pack(source: Path, rom: Path, out: Path, pins: Pins = PINS) -> None:
    env = cipher_env(rom, pins.rom)
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as scratch:
        plain = Path(scratch) / PLAIN
        with (
            lzma.open(plain, "wb", preset=9 | lzma.PRESET_EXTREME) as xz,
            tarfile.open(fileobj=xz, mode="w") as archive,
        ):
            for part in PARTS:
                archive.add(source / part, part, filter=normalized)
        asset = out / asset_name(sha256(plain))
        run(encrypting(str(plain), str(asset)), env)
    lines = packed(asset.name, sha256(asset), asset.stat().st_size, str(asset))
    print("\n".join(lines))


def checked(archive: tarfile.TarFile) -> tarfile.TarFile:
    for member in archive:
        plain = member.isfile() or member.isdir()
        if refusal := unsafe_member(member.name, plain=plain):
            raise SystemExit(refusal)
    return archive


def unseal(sealed: Path, rom: Path) -> None:
    rom.parent.mkdir(parents=True, exist_ok=True)
    key = {"PATH": required("PATH"), "SM_ROM_KEY": required("SM_ROM_KEY")}
    run(unsealing(str(sealed), str(rom)), key)


def sweep(destination: Path, replaced: Path) -> None:
    siblings = FrozenList(destination.parent.iterdir())
    kept = FrozenList((
        replaced,
        *(path.resolve() for path in siblings if path.is_symlink()),
    ))
    for path in siblings:
        if (
            path.name.startswith(f".{destination.name}.")
            and path.is_dir()
            and path.resolve() not in kept
        ):
            shutil.rmtree(path)


def fetch(
    rom: Path,
    destination: Path,
    local: Path | None,
    sealed: Path | None,
    pins: Pins = PINS,
) -> None:
    if sealed is not None:
        unseal(sealed, rom)
    env = cipher_env(rom, pins.rom)
    with tempfile.TemporaryDirectory() as scratch:
        asset = local or Path(scratch) / ASSET
        if local is None:
            run(
                downloading(str(asset)),
                {key: value for key, value in env.items() if key == "PATH"},
            )
        if refusal := asset_refusal(str(asset), sha256(asset), pins.asset):
            raise SystemExit(refusal)
        plain = Path(scratch) / PLAIN
        run(decrypting(str(asset), str(plain)), env)
        destination.parent.mkdir(parents=True, exist_ok=True)
        lock = destination.parent / f".{destination.name}.lock"
        with lock.open("w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)
            replaced = destination.resolve()
            try:
                install = Path(
                    tempfile.mkdtemp(
                        prefix=f".{destination.name}.", dir=destination.parent
                    )
                )
                with tarfile.open(plain, "r:xz") as archive:
                    checked(archive).extractall(install, filter="data")
                heads = FrozenList(
                    first_line(index.read_text(encoding="utf-8"))
                    for index in install.glob(f"cache/*/{ROW_INDEX}")
                )
                if refusal := other_format(heads, pins.cache):
                    raise SystemExit(refusal)
                _ = (install / INSTALLED).write_text(
                    stamp(pins), encoding="utf-8"
                )
                (install / ROM_LINK).symlink_to(rom.resolve())
                link = install.with_name(f"{install.name}.link")
                link.symlink_to(install.name)
                _ = link.replace(destination)
            finally:
                sweep(destination, replaced)


def stamped(destination: Path) -> str | None:
    try:
        return (destination / INSTALLED).read_text(encoding="utf-8")
    except OSError, UnicodeError:
        return None


def current(destination: Path, pins: Pins = PINS) -> str | None:
    return stale(str(destination), stamped(destination), pins)


def check(destination: Path, pins: Pins = PINS) -> int:
    if refusal := current(destination, pins):
        print(refusal)
        return 3
    return 0


def check_cache(cache: str | None, root: Path) -> int:
    if not cache:
        print("SM_CACHE is required; run through the runner", file=sys.stderr)
        return 2
    return check((root / cache).parent)


def installed() -> Path:
    chosen = os.environ.get("SM_REPLAY_DATA")
    return Path(chosen) if chosen else scratch() / "collab/replay-data/current"


def witnessed(
    receipts: Path,
    pins: Pins = PINS,
    *,
    installed: Callable[[], Path] = installed,
) -> FrozenOrderedDict[str, str] | str:
    destination = installed()
    resolved = destination.resolve()
    if refusal := stale(str(destination), stamped(resolved), pins):
        return refusal
    if not (resolved / ROM_LINK).is_file():
        return no_rom(str(destination))
    return witness(resolved, ROOT, receipts)


def supplied(
    command: Callable[[], int],
    pins: Pins = PINS,
    *,
    installed: Callable[[], Path] = installed,
) -> int:
    with tempfile.TemporaryDirectory(prefix="receipts.") as receipts:
        match witnessed(Path(receipts), pins, installed=installed):
            case str() as refusal:
                print(refusal)
                return 3
            case found:
                kept = os.environ.copy()
                os.environ.update(found)
                try:
                    return command()
                finally:
                    os.environ.clear()
                    os.environ.update(kept)


def main() -> int:
    parser = argparse.ArgumentParser(description=DESCRIPTION)
    commands = parser.add_subparsers(dest="command", required=True)
    fetching = commands.add_parser("fetch", help=FETCH_HELP)
    _ = fetching.add_argument("rom", type=Path)
    _ = fetching.add_argument("destination", type=Path)
    _ = fetching.add_argument("--asset", type=Path, help=ASSET_HELP)
    _ = fetching.add_argument("--sealed-rom", type=Path, help=SEALED_HELP)
    checking = commands.add_parser("check", help=CHECK_HELP)
    _ = checking.add_argument("destination", type=Path)
    packing = commands.add_parser("pack", help=PACK_HELP)
    _ = packing.add_argument("source", type=Path)
    _ = packing.add_argument("rom", type=Path)
    _ = packing.add_argument("out", type=Path)
    args = parser.parse_args(namespace=Arguments())
    if args.command == "fetch":
        fetch(args.rom, args.destination, args.asset, args.sealed_rom)
    elif args.command == "check":
        return check(args.destination)
    else:
        pack(args.source, args.rom, args.out)
    return 0
