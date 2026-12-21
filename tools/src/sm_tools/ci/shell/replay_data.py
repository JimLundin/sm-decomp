import hashlib
import lzma
import os
import sys
import tarfile
from argparse import ArgumentParser
from contextlib import contextmanager
from fcntl import LOCK_EX, LOCK_SH, flock
from lzma import PRESET_EXTREME
from pathlib import Path, PurePosixPath
from shutil import rmtree
from tarfile import TarFile, TarInfo
from tempfile import mkdtemp
from typing import Final, final
lazy from collections.abc import Callable, Generator, Iterator

from std.collections import FrozenList, FrozenOrderedDict
from std.result import Err, Ok, catching
lazy from std.collections import ReadableMapping, ReadableSequence
lazy from std.result import Result

from sm_tools.ci.core.replay_data import (
    ASSET,
    ASSET_HELP,
    CACHE_FORMAT,
    CHECK_HELP,
    DEFAULT_ROM,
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
    manifest,
    manifest_digest,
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
from sm_tools.shell.engine_runner import publish
from sm_tools.shell.io import (
    ensure_directory,
    file_task,
    is_file,
    read_bytes,
    temporary_directory,
)
from sm_tools.shell.process import streamed

CACHE_HEADER: Final = CACHE_FORMAT.encode("ascii")
ROW_INDEX_PATTERN: Final = f"cache/*/{ROW_INDEX}"
FILE_DIGESTS: Final = "files.sha256"
LOCK_FILE: Final = ".replay-data.lock"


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
    return file_task(file_hash, path)


def file_hash(path: Path) -> str:
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def file_digests(destination: Path) -> str:
    return manifest(
        FrozenList(
            entry
            for part in PARTS
            for entry in installed_hashes(destination, destination / part)
        )
    )


def installed_hashes(
    root: Path, part: Path
) -> Iterator[tuple[PurePosixPath, str]]:
    for path in (part, *part.rglob("*")):
        if path.is_symlink():
            raise OSError(path)
        if path.is_file():
            yield PurePosixPath(path.relative_to(root)), file_hash(path)
        elif not path.is_dir():
            raise OSError(path)


def checked_manifest(recorded: str, pins: Pins) -> bool:
    return bool(recorded) and (
        pins.files is None or manifest_digest(recorded) == pins.files
    )


def verified_inputs(
    destination: Path, pins: Pins = PINS, *, install: Path | None = None
) -> str | None:
    location = str(install or destination)
    if refusal := stale(location, stamped(destination), pins=pins):
        return refusal
    rom = destination / ROM_LINK
    if file_task(rom.is_symlink):
        return f"replay data at {location} uses a linked ROM; reinstall it with replay-data fetch"
    digest = catching(OSError)(sha256)(rom)
    if isinstance(digest, Err):
        return no_rom(location)
    if digest.value != pins.rom:
        return not_the_rom(str(rom))

    return (
        None
        if manifest_matches(destination, pins)
        else (
            f"replay data at {location} differs from its installation or lacks a file manifest;"
            " reinstall the pinned replay data with replay-data fetch"
        )
    )


@catching(OSError, UnicodeError)
def compare_manifest(destination: Path, pins: Pins) -> bool:
    recorded = (destination / FILE_DIGESTS).read_text(encoding="utf-8")
    return (
        checked_manifest(recorded, pins)
        and file_digests(destination) == recorded
    )


def manifest_matches(destination: Path, pins: Pins) -> bool:
    matched = file_task(compare_manifest, destination, pins)
    if isinstance(matched, Err):
        return False
    return matched.value


def required(name: str) -> str:
    match os.environ.get(name):
        case str() as value:
            return value
        case _:
            raise KeyError(name)


def cipher_env(rom: Path, pin: str = ROM_SHA256) -> FrozenOrderedDict[str, str]:
    return cipher_image(read_bytes(rom), rom=rom, pin=pin)


def cipher_image(
    image: bytes, *, rom: Path, pin: str
) -> FrozenOrderedDict[str, str]:
    match passphrase(image, pin):
        case Ok(key):
            return FrozenOrderedDict.of({
                "PATH": required("PATH"),
                "SM_SEED_PASSPHRASE": key,
            })
        case _:
            raise SystemExit(not_the_rom(str(rom)))


@contextmanager
def locked_installation_folder(
    folder: Path, *, exclusive: bool
) -> Generator[bool]:
    lock = catching(FileNotFoundError)((folder / LOCK_FILE).open)("a+b")
    if isinstance(lock, Err):
        yield False
        return
    with lock.value as file:
        flock(file, LOCK_EX if exclusive else LOCK_SH)
        yield True


@contextmanager
def held_installation(destination: Path) -> Generator[Path | None]:
    parent = file_task(destination.parent.resolve)
    with locked_installation_folder(parent, exclusive=False) as held:
        if not held:
            yield None
            return
        resolved = file_task(destination.resolve)
        if resolved.parent == parent:
            yield resolved
            return
        with locked_installation_folder(
            resolved.parent, exclusive=False
        ) as target:
            yield resolved if target else None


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


def archive_manifest(path: Path) -> str:
    with tarfile.open(path, "r:xz") as archive:
        members = FrozenList(
            member
            for member in checked(archive).getmembers()
            if member.isfile()
        )
        if not any(lean_index(member) for member in members):
            message = "the replay data has no record cache indexes"
            raise SystemExit(message)
        return manifest(
            FrozenList(
                (PurePosixPath(member.name), member_digest(archive, member))
                for member in members
            )
        )


def lean_index(member: TarInfo) -> bool:
    return PurePosixPath(member.name).full_match(ROW_INDEX_PATTERN)


def member_digest(archive: TarFile, member: TarInfo) -> str:
    file = archive.extractfile(member)
    if file is None:
        raise OSError(member.name)
    digest = hashlib.sha256()
    with file:
        if lean_index(member):
            head = file.readline(len(CACHE_HEADER) + 3)
            if head.removesuffix(b"\n").removesuffix(b"\r") != CACHE_HEADER:
                message = f"{member.name}: expected {CACHE_FORMAT!r}"
                raise SystemExit(message)
            digest.update(head)
        while block := file.read(1024 * 1024):
            digest.update(block)
    return digest.hexdigest()


def compress(source: Path, *, plain: Path) -> None:
    with (
        lzma.open(plain, "wb", preset=9 | PRESET_EXTREME) as xz,
        tarfile.open(fileobj=xz, mode="w") as archive,
    ):
        for part in PARTS:
            archive.add(source / part, part, filter=normalized)


def pack(source: Path, rom: Path, *, out: Path, pins: Pins = PINS) -> None:
    env = cipher_env(rom, pins.rom)
    ensure_directory(out)
    with temporary_directory(parent=out) as scratch:
        plain = Path(scratch) / PLAIN
        file_task(compress, source, plain=plain)
        asset = out / asset_name(sha256(plain))
        file_digest = manifest_digest(file_task(archive_manifest, plain))
        _ = streamed(*encrypting(str(plain), str(asset)), env=env, check=True)
    lines = packed(
        asset.name,
        sha256(asset),
        size=file_task(asset.stat).st_size,
        path=str(asset),
        file_digest=file_digest,
    )
    _ = sys.stdout.write("\n".join(lines) + "\n")


def checked(archive: TarFile) -> TarFile:
    for member in archive:
        plain = member.isfile() or member.isdir()
        if refusal := unsafe_member(member.name, plain=plain):
            raise SystemExit(refusal)
    return archive


def unseal(sealed: Path, rom: Path) -> None:
    ensure_directory(rom.parent)
    key = FrozenOrderedDict.of({
        "PATH": required("PATH"),
        "SM_ROM_KEY": required("SM_ROM_KEY"),
    })
    _ = streamed(*unsealing(str(sealed), str(rom)), env=key, check=True)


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
            rmtree(path)


def write_installed_manifest(install: Path, pins: Pins) -> None:
    recorded = file_digests(install)
    if not checked_manifest(recorded, pins):
        message = "the extracted replay files do not match the pinned manifest"
        raise SystemExit(message)
    _ = (install / FILE_DIGESTS).write_text(recorded, encoding="utf-8")


def extracted(plain: Path, *, install: Path, pins: Pins) -> None:
    with tarfile.open(plain, "r:xz") as archive:
        checked(archive).extractall(install, filter="data")
    heads = FrozenList(
        first_line(index.read_text(encoding="utf-8"))
        for index in install.glob(ROW_INDEX_PATTERN)
    )
    if refusal := other_format(heads, pins.cache):
        raise SystemExit(refusal)
    write_installed_manifest(install, pins)
    _ = (install / INSTALLED).write_text(stamp(pins), encoding="utf-8")


def accept_asset(
    scratch: Path, *, local: Path | None, image: bytes, rom: Path, pins: Pins
) -> Path:
    env = cipher_image(image, rom=rom, pin=pins.rom)
    asset = local or scratch / ASSET
    if local is None:
        _ = streamed(
            *downloading(str(asset)),
            env=FrozenOrderedDict.of({"PATH": required("PATH")}),
            check=True,
        )
    if refusal := asset_refusal(str(asset), sha256(asset), pin=pins.asset):
        raise SystemExit(refusal)
    plain = scratch / PLAIN
    _ = streamed(*decrypting(str(asset), str(plain)), env=env, check=True)
    return plain


def installed_asset(
    plain: Path,
    *,
    destination: Path,
    image: bytes,
    export: Path | None,
    pins: Pins,
) -> None:
    replaced = destination.resolve()
    try:
        install = Path(
            mkdtemp(prefix=f".{destination.name}.", dir=destination.parent)
        )
        extracted(plain, install=install, pins=pins)
        _ = (install / ROM_LINK).write_bytes(image)
        if export is not None:
            export.parent.mkdir(parents=True, exist_ok=True)
            publish(export, image)
        link = install.with_name(f"{install.name}.link")
        link.symlink_to(install.name)
        _ = link.replace(destination)
    finally:
        sweep(destination, replaced)


def fetch(
    rom: Path,
    destination: Path,
    *,
    local: Path | None,
    sealed: Path | None,
    pins: Pins = PINS,
) -> None:
    ensure_directory(destination.parent)
    with locked_installation_folder(destination.parent, exclusive=True) as held:
        if not held:
            raise FileNotFoundError(destination.parent)
        with temporary_directory() as folder:
            scratch = Path(folder)
            source = scratch / ROM_LINK if sealed is not None else rom
            if sealed is not None:
                unseal(sealed, source)
            image = read_bytes(source)
            plain = accept_asset(
                scratch, local=local, image=image, rom=rom, pins=pins
            )
            file_task(
                installed_asset,
                plain,
                destination=destination,
                image=image,
                export=rom if sealed is not None else None,
                pins=pins,
            )


def stamped(destination: Path) -> str | None:
    stamp = catching(OSError, UnicodeError)(file_task)(
        (destination / INSTALLED).read_text, encoding="utf-8"
    )
    return stamp.value if isinstance(stamp, Ok) else None


def current(destination: Path, pins: Pins = PINS) -> str | None:
    return stale(str(destination), stamped(destination), pins=pins)


def check(destination: Path, pins: Pins = PINS) -> int:
    if refusal := current(destination, pins):
        _ = sys.stdout.write(f"{refusal}\n")
        return 3
    return 0


def check_cache(cache: str | None, root: Path) -> int:
    if not cache:
        _ = sys.stderr.write("SM_CACHE is required; run through the runner\n")
        return 2
    return check((root / cache).parent)


def installed(*, environment: ReadableMapping[str, str] = os.environ) -> Path:
    chosen = environment.get("SM_REPLAY_DATA")
    return Path(chosen) if chosen else scratch() / "collab/replay-data/current"


def witnessed(
    receipts: Path,
    pins: Pins = PINS,
    *,
    destination: Path | None = None,
    leased: Path | None = None,
) -> Result[FrozenOrderedDict[str, str], str]:
    chosen = destination or installed()
    resolved = leased or file_task(chosen.resolve)
    if refusal := stale(str(chosen), stamped(resolved), pins=pins):
        return Err(refusal)
    if not is_file(resolved / ROM_LINK):
        return Err(no_rom(str(chosen)))
    return Ok(witness(resolved, ROOT, receipts=receipts))


def supplied(
    command: Callable[[ReadableMapping[str, str]], int],
    pins: Pins = PINS,
    *,
    destination: Path | None = None,
    environment: ReadableMapping[str, str] = os.environ,
    verify: bool = False,
) -> int:
    chosen = destination or installed(environment=environment)
    with held_installation(chosen) as leased:
        if leased is None:
            _ = sys.stdout.write(f"{no_rom(str(chosen))}\n")
            return 3
        if verify and (
            refusal := verified_inputs(leased, pins, install=chosen)
        ):
            _ = sys.stderr.write(f"{refusal}\n")
            return 3
        with temporary_directory(prefix="receipts.") as receipts:
            found = witnessed(receipts, pins, destination=chosen, leased=leased)
            match found:
                case Ok(values):
                    return command(
                        FrozenOrderedDict(environment.items()) | values
                    )
                case _:
                    _ = sys.stdout.write(f"{found.error}\n")
                    return 3


def arguments(options: ReadableSequence[str]) -> Arguments:
    parser = ArgumentParser(description=DESCRIPTION)
    commands = parser.add_subparsers(dest="command", required=True)
    fetching = commands.add_parser("fetch", help=FETCH_HELP)
    _ = fetching.add_argument(
        "rom",
        type=Path,
        nargs="?",
        default=Path(DEFAULT_ROM),
        help="unheadered ROM (default: %(default)s)",
    )
    _ = fetching.add_argument("--asset", type=Path, help=ASSET_HELP)
    _ = fetching.add_argument("--sealed-rom", type=Path, help=SEALED_HELP)
    checking = commands.add_parser("check", help=CHECK_HELP)
    for command in (fetching, checking):
        _ = command.add_argument(
            "destination",
            type=Path,
            nargs="?",
            default=installed(),
            help="replay installation (default: %(default)s)",
        )
    packing = commands.add_parser("pack", help=PACK_HELP)
    _ = packing.add_argument("source", type=Path)
    _ = packing.add_argument("rom", type=Path)
    _ = packing.add_argument("out", type=Path)
    return parser.parse_args(options, namespace=Arguments())


def main() -> int:
    args = arguments(sys.argv[1:])
    if args.command == "fetch":
        fetch(
            args.rom, args.destination, local=args.asset, sealed=args.sealed_rom
        )
    elif args.command == "check":
        return check(args.destination)
    else:
        pack(args.source, args.rom, out=args.out)
    return 0
