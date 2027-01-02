import hashlib
import lzma
import os
import sys
import tarfile
from contextlib import contextmanager
from lzma import PRESET_EXTREME
from pathlib import Path, PurePosixPath
from shutil import rmtree
from tarfile import TarFile, TarInfo
from tempfile import mkdtemp
from typing import Annotated, Final, Literal, assert_never, final, override
lazy from collections.abc import Callable, Generator, Iterator

import standards_cli.arguments
from standards_cli.schema import Help, Positional
from std.collections import FrozenList, FrozenOrderedDict
from std.record import error, record
from std.result import Err, Ok, catching
lazy from std.collections import OrderedMapping, OrderedSequence
lazy from std.result import Result

from sm_tools.core.ci.replay_data import (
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
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.engine_runner import publish
from sm_tools.shell.application.io import (
    directory_entries,
    ensure_directory,
    file_task,
    is_file,
    locked_file,
    matching_files,
    read_bytes,
    read_text,
    resolved,
    temporary_directory,
    write_text,
)
from sm_tools.shell.application.process import streamed
from sm_tools.shell.interfaces.lane.scratch import scratch

CACHE_HEADER: Final = CACHE_FORMAT.encode("ascii")
ROW_INDEX_PATTERN: Final = f"cache/*/{ROW_INDEX}"
FILE_DIGESTS: Final = "files.sha256"
LOCK_FILE: Final = ".replay-data.lock"


@final
@record
class Fetch:
    command: Annotated[Literal["fetch"], Help(text=FETCH_HELP)]
    sources: Annotated[
        FrozenList[Path],
        Positional(
            metavar="PATH",
            text=f"optional ROM (default {DEFAULT_ROM}) and replay installation",
        ),
    ] = FrozenList[Path]()
    asset: Annotated[Path | None, Help(text=ASSET_HELP)] = None
    sealed_rom: Annotated[Path | None, Help(text=SEALED_HELP)] = None

    @property
    def rom(self) -> Path:
        match self.sources:
            case [rom, *_]:
                return rom
            case _:
                return Path(DEFAULT_ROM)

    @property
    def destination(self) -> Path:
        match self.sources:
            case [_, destination]:
                return destination
            case _:
                return installed()


@final
@record
class Check:
    command: Annotated[Literal["check"], Help(text=CHECK_HELP)]
    installation: Annotated[
        Path | None,
        Positional(text="replay installation", metavar="destination"),
    ] = None

    @property
    def destination(self) -> Path:
        return self.installation or installed()


@final
@record
class Pack:
    command: Annotated[Literal["pack"], Help(text=PACK_HELP)]
    source: Annotated[Path, Positional()]
    rom: Annotated[Path, Positional()]
    out: Annotated[Path, Positional()]


type Arguments = Fetch | Check | Pack


def sha256(path: Path) -> str:
    return file_task(file_hash, path)


def file_hash(path: Path) -> str:
    with file_task(path.open, "rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def file_digests(destination: Path) -> str:
    return manifest(
        FrozenList.of(
            entry
            for part in PARTS
            for entry in installed_hashes(destination, destination / part)
        )
    )


def installed_hashes(
    root: Path,
    part: Path,
) -> Iterator[tuple[PurePosixPath, str]]:
    for path in (part, *matching_files(part, "**/*")):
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
    destination: Path,
    pins: Pins = PINS,
    *,
    install: Path | None = None,
) -> str | None:
    location = str(install or destination)
    if refusal := stale(location, stamped(destination), pins=pins):
        return refusal
    rom = destination / ROM_LINK
    if file_task(rom.is_symlink):
        return f"replay data at {location} uses a linked ROM; reinstall it with replay-data fetch"
    digest = catching(OSError)(sha256)(rom)
    match digest:
        case Err():
            return no_rom(location)
        case _:
            pass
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
    recorded = read_text(destination / FILE_DIGESTS)
    return (
        checked_manifest(recorded, pins)
        and file_digests(destination) == recorded
    )


def manifest_matches(destination: Path, pins: Pins) -> bool:
    match matched := file_task(compare_manifest, destination, pins):
        case Err():
            return False
        case _:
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
    image: bytes,
    *,
    rom: Path,
    pin: str,
) -> FrozenOrderedDict[str, str]:
    match passphrase(image, pin):
        case Ok(key):
            return FrozenOrderedDict.of({
                "PATH": required("PATH"),
                "SM_SEED_PASSPHRASE": key,
            })
        case _:
            location = str(rom)
            raise SystemExit(not_the_rom(location))


@contextmanager
def locked_installation_folder(
    folder: Path,
    *,
    exclusive: bool,
) -> Generator[bool]:
    match lock := catching(FileNotFoundError)((folder / LOCK_FILE).open)("a+b"):
        case Err():
            yield False
            return
        case _:
            with lock.value as file, locked_file(file, exclusive=exclusive):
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


@final
@error
class ArchiveError(ValueError):
    message: str

    @override
    def __str__(self) -> str:
        return self.message


def accepted[T](found: Result[T, ArchiveError]) -> T:
    match found:
        case Err(error):
            raise SystemExit(str(error)) from error
        case Ok(value):
            return value
        case _:
            assert_never(found)


@catching(ArchiveError)
def archive_manifest(path: Path) -> str:
    with tarfile.open(path, "r:xz") as archive:
        members = FrozenList.of(
            member
            for member in checked(archive).getmembers()
            if member.isfile()
        )
        if not any(lean_index(member) for member in members):
            message = "the replay data has no record cache indexes"
            raise ArchiveError(message=message)
        return manifest(
            FrozenList.of(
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
                raise ArchiveError(message=message)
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
        contents = file_task(archive_manifest, plain)
        file_digest = manifest_digest(accepted(contents))
        command = encrypting(str(plain), str(asset))
        _ = streamed(*command, env=env, check=True)
    lines = packed(
        asset.name,
        sha256(asset),
        size=file_task(asset.stat).st_size,
        path_text=str(asset),
        file_digest=file_digest,
    )
    _ = sys.stdout.write("\n".join(lines) + "\n")


def checked(archive: TarFile) -> TarFile:
    for member in archive:
        plain = member.isfile() or member.isdir()
        if refusal := unsafe_member(member.name, plain=plain):
            raise ArchiveError(message=refusal)
    return archive


def unseal(sealed: Path, rom: Path) -> None:
    ensure_directory(rom.parent)
    key = FrozenOrderedDict.of({
        "PATH": required("PATH"),
        "SM_ROM_KEY": required("SM_ROM_KEY"),
    })
    command = unsealing(str(sealed), str(rom))
    _ = streamed(*command, env=key, check=True)


def sweep(destination: Path, replaced: Path) -> None:
    siblings = directory_entries(destination.parent)
    kept = FrozenList(
        replaced,
        *(path.resolve() for path in siblings if path.is_symlink()),
    )
    for path in siblings:
        if (
            path.name.startswith(f".{destination.name}.")
            and path.is_dir()
            and path.resolve() not in kept
        ):
            file_task(rmtree, path)


def write_installed_manifest(install: Path, pins: Pins) -> None:
    recorded = file_digests(install)
    if not checked_manifest(recorded, pins):
        message = "the extracted replay files do not match the pinned manifest"
        raise ArchiveError(message=message)
    write_text(install / FILE_DIGESTS, recorded)


def extracted(plain: Path, *, install: Path, pins: Pins) -> None:
    with tarfile.open(plain, "r:xz") as archive:
        checked(archive).extractall(install, filter="data")
    heads = FrozenList.of(
        first_line(index.read_text(encoding="utf-8"))
        for index in matching_files(install, ROW_INDEX_PATTERN)
    )
    if refusal := other_format(heads, pins.cache):
        raise ArchiveError(message=refusal)
    write_installed_manifest(install, pins)
    write_text(install / INSTALLED, stamp(pins))


def accept_asset(
    scratch: Path,
    *,
    local: Path | None,
    image: bytes,
    rom: Path,
    pins: Pins,
) -> Path:
    env = cipher_image(image, rom=rom, pin=pins.rom)
    asset = local or scratch / ASSET
    if local is None:
        command = downloading(str(asset))
        _ = streamed(
            *command,
            env=FrozenOrderedDict.of({"PATH": required("PATH")}),
            check=True,
        )
    if refusal := asset_refusal(str(asset), sha256(asset), pin=pins.asset):
        raise SystemExit(refusal)
    plain = scratch / PLAIN
    command = decrypting(str(asset), str(plain))
    _ = streamed(*command, env=env, check=True)
    return plain


@catching(ArchiveError)
def installed_asset(
    plain: Path,
    *,
    destination: Path,
    image: bytes,
    export: Path | None,
    pins: Pins,
) -> None:
    replaced = resolved(destination)
    try:
        install = Path(
            file_task(
                mkdtemp, prefix=f".{destination.name}.", dir=destination.parent
            )
        )
        extracted(plain, install=install, pins=pins)
        _ = file_task((install / ROM_LINK).write_bytes, image)
        if export is not None:
            export.parent.mkdir(parents=True, exist_ok=True)
            publish(export, image)
        link = install.with_name(f"{install.name}.link")
        file_task(link.symlink_to, install.name)
        _ = file_task(link.replace, destination)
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
            result = file_task(
                installed_asset,
                plain,
                destination=destination,
                image=image,
                export=rom if sealed is not None else None,
                pins=pins,
            )
            accepted(result)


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


def installed(*, environment: OrderedMapping[str, str] | None = None) -> Path:
    inherited = (
        environment
        if environment is not None
        else FrozenOrderedDict.of(os.environ)
    )
    chosen = inherited.get("SM_REPLAY_DATA")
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
        message = no_rom(str(chosen))
        return Err(message)
    return Ok(witness(resolved, ROOT, receipts=receipts))


def supplied(
    command: Callable[[OrderedMapping[str, str]], int],
    pins: Pins = PINS,
    *,
    destination: Path | None = None,
    environment: OrderedMapping[str, str] | None = None,
    verify: bool = False,
) -> int:
    inherited = (
        environment
        if environment is not None
        else FrozenOrderedDict.of(os.environ)
    )
    chosen = destination or installed(environment=inherited)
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
                        FrozenOrderedDict(source=inherited.items()) | values
                    )
                case _:
                    _ = sys.stdout.write(f"{found.error}\n")
                    return 3


def arguments(options: OrderedSequence[str]) -> Arguments:
    parser = standards_cli.arguments.build(
        Arguments, program="replay-data", description=DESCRIPTION
    )
    match parsed := parser.parse(options):
        case Fetch(sources=[_, _, _, *_]):
            return parser.program.error(
                "fetch accepts at most a ROM and a destination"
            )
        case _:
            return parsed


def main() -> int:
    match args := arguments(FrozenList.of(sys.argv[1:])):
        case Fetch():
            fetch(
                args.rom,
                args.destination,
                local=args.asset,
                sealed=args.sealed_rom,
            )
        case Check():
            return check(args.destination)
        case Pack():
            pack(args.source, args.rom, out=args.out)
        case _:
            assert_never(args)
    return 0
