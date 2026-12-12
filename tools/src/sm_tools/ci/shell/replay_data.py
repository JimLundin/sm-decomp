import lzma
import os
import subprocess
import sys
import tarfile
from argparse import ArgumentParser
from fcntl import LOCK_EX, flock
from hashlib import file_digest
from lzma import PRESET_EXTREME
from pathlib import Path
from shutil import rmtree
from tarfile import TarFile, TarInfo
from tempfile import TemporaryDirectory, mkdtemp
from typing import final
lazy from collections.abc import Callable, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict
from std.result import Err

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


@final
class Arguments:
    command: str = ""
    rom: Path = Path()
    destination: Path = Path()
    asset: Path | None = None
    sealed_rom: Path | None = None
    source: Path = Path()
    out: Path = Path()


def sha256(path: Path) -> str:
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def required(name: str) -> str:
    match os.environ.get(name):
        case str() as value:
            return value
        case _:
            raise KeyError(name)


def cipher_env(
    rom: Path, *, pin: str = ROM_SHA256
) -> FrozenOrderedDict[str, str]:
    key = passphrase(rom.read_bytes(), pin=pin)
    if isinstance(key, Err):
        raise SystemExit(not_the_rom(str(rom)))
    return FrozenOrderedDict((
        ("PATH", required("PATH")),
        ("SM_SEED_PASSPHRASE", key.value),
    ))


def first_line(text: str) -> str:
    head, _, _ = text.partition("\n")
    return head


def normalized(info: TarInfo) -> TarInfo:
    return info.replace(
        mtime=0,
        uid=0,
        gid=0,
        uname="",
        gname="",
        mode=0o755 if info.isdir() else 0o644,
        deep=False,
    )


def run(command: Sequence[str], *, env: Mapping[str, str]) -> None:
    _ = subprocess.run(command, env=env, check=True)


def pack(source: Path, *, rom: Path, out: Path, pins: Pins = PINS) -> None:
    env = cipher_env(rom, pin=pins.rom)
    out.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=out) as scratch:
        plain = Path(scratch) / PLAIN
        with (
            lzma.open(plain, "wb", preset=9 | PRESET_EXTREME) as xz,
            tarfile.open(fileobj=xz, mode="w") as archive,
        ):
            for part in PARTS:
                archive.add(source / part, part, filter=normalized)
        asset = out / asset_name(sha256(plain))
        run(encrypting(str(plain), asset=str(asset)), env=env)
    lines = packed(
        asset.name,
        digest=sha256(asset),
        size=asset.stat().st_size,
        path=str(asset),
    )
    print("\n".join(lines))


def checked(archive: TarFile) -> TarFile:
    for member in archive:
        plain = member.isfile() or member.isdir()
        if refusal := unsafe_member(member.name, plain=plain):
            raise SystemExit(refusal)
    return archive


def unseal(sealed: Path, *, rom: Path) -> None:
    rom.parent.mkdir(parents=True, exist_ok=True)
    key = FrozenOrderedDict[str, str]((
        ("PATH", required("PATH")),
        ("SM_ROM_KEY", required("SM_ROM_KEY")),
    ))
    run(unsealing(str(sealed), rom=str(rom)), env=key)


def sweep(destination: Path, *, replaced: Path) -> None:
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
            rmtree(path)


def fetch(
    rom: Path,
    *,
    destination: Path,
    local: Path | None,
    sealed: Path | None,
    pins: Pins = PINS,
) -> None:
    if sealed is not None:
        unseal(sealed, rom=rom)
    env = cipher_env(rom, pin=pins.rom)
    with TemporaryDirectory() as scratch:
        asset = verified_asset(local, scratch=Path(scratch), env=env, pins=pins)
        plain = Path(scratch) / PLAIN
        run(decrypting(str(asset), plain=str(plain)), env=env)
        destination.parent.mkdir(parents=True, exist_ok=True)
        lock = destination.parent / f".{destination.name}.lock"
        with lock.open("w") as held:
            flock(held, LOCK_EX)
            replaced = destination.resolve()
            try:
                install(plain, rom=rom, destination=destination, pins=pins)
            finally:
                sweep(destination, replaced=replaced)


def verified_asset(
    local: Path | None, *, scratch: Path, env: Mapping[str, str], pins: Pins
) -> Path:
    asset = local or scratch / ASSET
    if local is None:
        run(
            downloading(str(asset)),
            env=FrozenOrderedDict(
                (key, value) for key, value in env.items() if key == "PATH"
            ),
        )
    if refusal := asset_refusal(
        str(asset), digest=sha256(asset), pin=pins.asset
    ):
        raise SystemExit(refusal)
    return asset


def install(plain: Path, *, rom: Path, destination: Path, pins: Pins) -> None:
    installed_at = Path(
        mkdtemp(prefix=f".{destination.name}.", dir=destination.parent)
    )
    with tarfile.open(plain, "r:xz") as archive:
        checked(archive).extractall(installed_at, filter="data")
    heads = FrozenList(
        first_line(index.read_text(encoding="utf-8"))
        for index in installed_at.glob(f"cache/*/{ROW_INDEX}")
    )
    if refusal := other_format(heads, pin=pins.cache):
        raise SystemExit(refusal)
    _ = (installed_at / INSTALLED).write_text(stamp(pins), encoding="utf-8")
    (installed_at / ROM_LINK).symlink_to(rom.resolve())
    link = installed_at.with_name(f"{installed_at.name}.link")
    link.symlink_to(installed_at.name)
    _ = link.replace(destination)


def stamped(destination: Path) -> str | None:
    try:
        return (destination / INSTALLED).read_text(encoding="utf-8")
    except OSError, UnicodeError:
        return None


def current(destination: Path, *, pins: Pins = PINS) -> str | None:
    return stale(str(destination), stamped=stamped(destination), pins=pins)


def check(destination: Path, *, pins: Pins = PINS) -> int:
    if refusal := current(destination, pins=pins):
        print(refusal)
        return 3
    return 0


def check_cache(cache: str | None, *, root: Path) -> int:
    if not cache:
        print("SM_CACHE is required; run through the runner", file=sys.stderr)
        return 2
    return check((root / cache).parent)


def installed() -> Path:
    chosen = os.environ.get("SM_REPLAY_DATA")
    return Path(chosen) if chosen else scratch() / "collab/replay-data/current"


def witnessed(
    receipts: Path, *, pins: Pins = PINS
) -> FrozenOrderedDict[str, str] | str:
    destination = installed()
    resolved = destination.resolve()
    if refusal := stale(str(destination), stamped=stamped(resolved), pins=pins):
        return refusal
    if not (resolved / ROM_LINK).is_file():
        return no_rom(str(destination))
    return witness(resolved, top=ROOT, receipts=receipts)


def supplied(command: Callable[[], int], *, pins: Pins = PINS) -> int:
    with TemporaryDirectory(prefix="receipts.") as receipts:
        match witnessed(Path(receipts), pins=pins):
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
    parser = ArgumentParser(description=DESCRIPTION)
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
        fetch(
            args.rom,
            destination=args.destination,
            local=args.asset,
            sealed=args.sealed_rom,
        )
    elif args.command == "check":
        return check(args.destination)
    else:
        pack(args.source, rom=args.rom, out=args.out)
    return 0
