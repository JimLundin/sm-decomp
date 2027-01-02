import tarfile
from os import environ
from pathlib import Path
from subprocess import DEVNULL, PIPE
from sys import stdout
from tempfile import mkdtemp
from typing import Final, Literal, NotRequired, TypedDict, final

from std.codec import TomlValue
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedCollection,
    OrderedMapping,
    OrderedSequence,
)
from std.record import record
from std.result import catching, raised
from tomli_w import dumps

from sm_tools.core.ci.replay_data import ROW, decrypting
from sm_tools.core.oracle.record_caches import Recording, corpus_command
from sm_tools.core.oracle.relock import BUNDLE
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    resolved,
    temporary_directory,
    user_home,
)
from sm_tools.shell.application.process import (
    foreground,
    installed_program,
    streamed,
)
from sm_tools.shell.application.repository_data import (
    LockRowId,
    ReplayLock,
    read,
)
from sm_tools.shell.interfaces.ci.replay_data import (
    cipher_env,
    sha256,
)
from sm_tools.shell.interfaces.repository.report import query_catalog


class BundlePin(TypedDict, closed=True):
    name: str
    sha256: str


class CaptureSources(TypedDict, extra_items=TomlValue):
    bundles: FrozenList[BundlePin]


def pinned_archive(lock: Path, store: Path) -> Path:
    [pin] = read(lock, schema=CaptureSources).get("bundles")
    name = pin.get("name")
    if Path(name).name != name:
        message = "Invalid recording bundle name"
        raise ValueError(message)
    archive = store / name
    file_task(store.mkdir, mode=0o700, parents=True, exist_ok=True)
    if not file_task(archive.exists):
        with temporary_directory(parent=store) as directory:
            fresh = directory / name
            _ = streamed(
                "gh",
                "release",
                "download",
                "ci-data",
                "--repo",
                "JimLundin/sm-decomp",
                "--pattern",
                name,
                "--dir",
                str(directory),
                check=True,
            )
            if sha256(fresh) != pin.get("sha256"):
                message = "Downloaded recording bundle differs from the lock"
                raise ValueError(message)
            _ = file_task(fresh.replace, archive)
    elif sha256(archive) != pin.get("sha256"):
        message = "Cached recording bundle differs from the lock"
        raise ValueError(message)
    return archive


def inputs(lock: Path, *, folder: Path, rom: Path) -> Path:
    cache = Path(environ.get("XDG_CACHE_HOME") or user_home() / ".cache")
    archive = pinned_archive(lock, cache / "sm-decomp/recordings")
    plain = folder / "inputs.tar.gz"
    command = decrypting(str(archive), str(plain))
    _ = streamed(*command, env=cipher_env(rom), check=True)
    file_task(unpack, plain, folder=folder)
    return folder / BUNDLE


def unpack(plain: Path, *, folder: Path) -> None:
    with tarfile.open(plain, "r:gz") as tar:
        tar.extractall(folder, filter="data")


INDEX: Final = ROOT / "scenarios/replay/index.toml"
BASELINE: Final = INDEX.with_name("baseline.toml")


class LockRow(TypedDict, extra_items=TomlValue):
    id: LockRowId
    start: str
    pads: str
    frames: int
    seed_record: NotRequired[str]


def write_lock(
    output: Path,
    *,
    template: Path,
    rows: OrderedSequence[LockRow | FrozenOrderedDict[str, TomlValue]],
) -> Path:
    source = read(template, schema=ReplayLock)
    document = FrozenOrderedDict[str, TomlValue](
        *(
            (key, value)
            for key, value in source.items()
            if key not in {"row", "bundles"}
        ),
        ("row", FrozenList.of(rows)),
    )
    ensure_directory(output.parent)
    raised(write_toml(output, document))
    return output


def private_run(row: str) -> Path:
    out = ROOT / "target/recordings"
    ensure_directory(out)
    return Path(file_task(mkdtemp, prefix=f"{row}-", dir=out))


@catching(OSError, TypeError, ValueError)
def write_toml(path: Path, document: OrderedMapping[str, TomlValue]) -> None:
    text = dumps(FrozenOrderedDict.of(document))
    _ = file_task(path.write_text, text, encoding="utf-8")


def build(
    *,
    targets: Literal["oracle", "oracle-and-replay"] = "oracle-and-replay",
    oracle_example: str | None = None,
) -> Path:
    cargo = installed_program(environ.get("CARGO") or "cargo")
    if cargo is None:
        message = "Cargo is required to build the recording tools"
        raise ValueError(message)
    target = resolved(Path(environ.get("CARGO_TARGET_DIR") or ROOT / "target"))
    verify = (
        ("-p", "verify", "--bin", "replay")
        if targets == "oracle-and-replay"
        else ()
    )
    example = ("--example", oracle_example) if oracle_example else ()
    _ = foreground(
        FrozenList(
            cargo,
            "build",
            "--locked",
            "--profile",
            "verify",
            "--target-dir",
            str(target),
            "-p",
            "oracle",
            "--bin",
            "oracle",
            *example,
            *verify,
        ),
        cwd=ROOT,
        check=True,
    )
    return target / "verify"


def selected(tools: Path, cases: OrderedCollection[str]) -> tuple[str, Path]:
    catalog = query_catalog(
        str(tools / "replay"), index=str(INDEX), baseline=str(BASELINE)
    )
    known = FrozenOrderedDict.of_pairs(
        (str(case.id), case.declaration.get("row")) for case in catalog.cases
    )
    for identity in cases:
        if identity not in known:
            message = f"Unknown replay case: {identity}"
            raise ValueError(message)
    rows = FrozenOrderedSet.of(known.get(identity) for identity in cases)
    if len(rows) != 1:
        message = "Select cases sharing a single recording row"
        raise ValueError(message)
    [selected] = rows
    match selected:
        case str(row) if ROW.fullmatch(row):
            return row, ROOT / catalog.index_lock
        case _:
            message = "Invalid recording row"
            raise ValueError(message)


def watch_sites(path: Path) -> str:
    if not file_task(path.exists):
        return ""
    with file_task(path.open, encoding="ascii") as stream:
        header = stream.readline().split()
    if header[:2] != ["#", "watched"]:
        message = f"Invalid capture watch header: {path}"
        raise ValueError(message)
    return ",".join(header[2:])


def capture(
    command: OrderedSequence[str],
    *,
    temp: Path,
    row: str,
    words: str | None = None,
) -> str:
    lsnes = installed_program(environ.get("SM_LSNES") or "lsnes")
    if lsnes is None:
        message = "Install lsnes rr2-beta23 or set SM_LSNES"
        raise ValueError(message)
    prefix = () if environ.get("DISPLAY") else ("xvfb-run", "-a")
    watch = ("--watch-words", words) if words is not None else ()
    result = foreground(
        FrozenList(*prefix, *command, *watch),
        stdout=PIPE if words is not None else DEVNULL,
        stderr=DEVNULL,
        check=False,
        env=FrozenOrderedDict(
            *environ.items(),
            ("SM_LSNES", lsnes),
            ("TMPDIR", str(temp)),
        ),
    )
    if result.returncode:
        match result.returncode:
            case 65:
                reason = "pad pin differs"
            case 66:
                reason = "seed pin differs"
            case 67:
                reason = "edit pin differs"
            case status:
                reason = f"capture failed (exit {status})"
        message = f"{row}: {reason}"
        raise ValueError(message)
    return result.stdout or ""


@final
@record
class ReplayCatalogue:
    index: Path = INDEX
    baseline: Path | None = BASELINE
    cwd: Path = ROOT


STOCK_CATALOGUE: Final = ReplayCatalogue()


@final
@record
class Segment:
    row: str
    lock: Path
    data: Path
    tools: Path
    folder: Path

    @property
    def cache(self) -> Path:
        return self.folder / "cache"

    def record(
        self,
        *,
        bundle: Path,
        temp: Path,
        watches: str | None = None,
        words: str | None = None,
    ) -> str:
        command = corpus_command(
            FrozenList(str(self.tools / "oracle")),
            recording=Recording(
                lock=str(self.lock),
                rom=str(self.data / "sm.smc"),
                bundle=str(bundle),
            ),
            cache=str(self.cache),
            row=self.row,
            watches=watches
            if watches is not None
            else file_task(
                watch_sites, self.data / "cache" / self.row / "hits.txt"
            ),
        )
        _ = stdout.write(f"Recording {self.row} in {self.folder}\n")
        _ = stdout.flush()
        return capture(command, temp=temp, row=self.row, words=words)

    def replay(
        self,
        cases: OrderedCollection[str],
        *,
        bundle: Path,
        receipt: str,
        catalogue: ReplayCatalogue = STOCK_CATALOGUE,
    ) -> int:
        flags = FrozenList.of(arg for case in cases for arg in ("--case", case))
        destination = self.folder / receipt
        baseline = catalogue.baseline
        floor = ("--baseline", str(baseline)) if baseline is not None else ()
        result = foreground(
            FrozenList(
                str(self.tools / "replay"),
                "check" if baseline is not None else "run",
                str(catalogue.index),
                *floor,
                *flags,
                "--rom",
                str(self.data / "sm.smc"),
                "--cache",
                str(self.cache),
                "--native",
                str(self.data / "native"),
                "--bundle",
                str(bundle),
                "--write",
                str(destination),
            ),
            cwd=catalogue.cwd,
            check=False,
        )
        if file_task(destination.exists):
            _ = stdout.write(f"Receipt: {destination}\n")
        return result.returncode
