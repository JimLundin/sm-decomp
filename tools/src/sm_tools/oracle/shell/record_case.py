import subprocess
import tarfile
from argparse import ArgumentParser
from os import environ
from pathlib import Path
from shlex import join
from shutil import which
from subprocess import PIPE, STDOUT, CalledProcessError, Popen
from sys import stderr, stdout
from tempfile import TemporaryDirectory, mkdtemp
from typing import IO, Final, TypedDict, final

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    ReadableSequence,
)
from std.record import record
from std.result import Err, catching
from std.schema import TomlValue

from sm_tools.ci.core.replay_data import decrypting
from sm_tools.ci.shell.replay_data import (
    cipher_env,
    held_installation,
    installed,
    sha256,
)
from sm_tools.oracle.core.record_caches import ROW, Recording, corpus_command
from sm_tools.oracle.core.relock import BUNDLE
from sm_tools.repository.shell.report import query_catalog
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.repository_data import read


class BundlePin(TypedDict, closed=True):
    name: str
    sha256: str


class CaptureSources(TypedDict, extra_items=TomlValue):
    bundles: FrozenList[BundlePin]


@final
class Arguments:
    cases: ReadableSequence[str] = ()
    bundle: Path | None = None


def pinned_archive(lock: Path, store: Path) -> Path:
    (pin,) = read(lock, schema=CaptureSources).get("bundles")
    name = pin.get("name")
    digest = pin.get("sha256")
    if Path(name).name != name:
        message = "Invalid recording bundle name"
        raise ValueError(message)
    archive = store / name
    store.mkdir(mode=0o700, parents=True, exist_ok=True)
    if not archive.exists():
        with TemporaryDirectory(dir=store) as directory:
            fresh = Path(directory) / name
            _ = subprocess.run(
                FrozenList((
                    "gh",
                    "release",
                    "download",
                    "ci-data",
                    "--repo",
                    "JimLundin/sm-decomp",
                    "--pattern",
                    name,
                    "--dir",
                    directory,
                )),
                check=True,
            )
            if sha256(fresh) != digest:
                message = "Downloaded recording bundle differs from the lock"
                raise ValueError(message)
            _ = fresh.replace(archive)
    elif sha256(archive) != digest:
        message = "Cached recording bundle differs from the lock"
        raise ValueError(message)
    return archive


def inputs(lock: Path, *, folder: Path, rom: Path) -> Path:
    cache = Path(environ.get("XDG_CACHE_HOME") or Path.home() / ".cache")
    archive = pinned_archive(lock, cache / "sm-decomp/recordings")
    plain = folder / "inputs.tar.gz"
    _ = subprocess.run(
        decrypting(str(archive), str(plain)), env=cipher_env(rom), check=True
    )
    with tarfile.open(plain, "r:gz") as tar:
        tar.extractall(folder, filter="data")
    return folder / BUNDLE


INDEX: Final = ROOT / "scenarios/replay/index.toml"
BASELINE: Final = INDEX.with_name("baseline.toml")


def build() -> Path:
    cargo = which(environ.get("CARGO") or "cargo")
    if cargo is None:
        message = "Cargo is required to build the recording tools"
        raise ValueError(message)
    target = Path(environ.get("CARGO_TARGET_DIR") or ROOT / "target").resolve()
    _ = subprocess.run(
        (
            cargo,
            "build",
            "--locked",
            "--profile",
            "verify",
            "--target-dir",
            target,
            "-p",
            "oracle",
            "--bin",
            "oracle",
            "-p",
            "verify",
            "--bin",
            "replay",
        ),
        cwd=ROOT,
        check=True,
    )
    return target / "verify"


def selected(tools: Path, cases: ReadableSequence[str]) -> tuple[str, Path]:
    catalog = query_catalog(
        str(tools / "replay"), index=str(INDEX), baseline=str(BASELINE)
    )
    known = FrozenOrderedDict(
        (str(case.id), case.declaration.get("row")) for case in catalog.cases
    )
    for identity in cases:
        if identity not in known:
            message = f"Unknown replay case: {identity}"
            raise ValueError(message)
    rows = FrozenOrderedSet(known.get(identity) for identity in cases)
    if len(rows) != 1:
        message = "Select cases sharing a single recording row"
        raise ValueError(message)
    (row,) = rows
    if not isinstance(row, str) or not ROW.fullmatch(row):
        message = "Invalid recording row"
        raise ValueError(message)
    return row, ROOT / catalog.index_lock


def watch_sites(path: Path) -> str:
    if not path.exists():
        return ""
    with path.open(encoding="ascii") as stream:
        header = stream.readline().split()
    if header[:2] != ["#", "watched"]:
        message = f"Invalid capture watch header: {path}"
        raise ValueError(message)
    return ",".join(header[2:])


def capture(command: ReadableSequence[str], *, temp: Path, row: str) -> None:
    lsnes = which(environ.get("SM_LSNES") or "lsnes")
    if lsnes is None:
        message = "Install lsnes rr2-beta23 or set SM_LSNES"
        raise ValueError(message)
    prefix = () if environ.get("DISPLAY") else ("xvfb-run", "-a")
    with Popen(
        (*prefix, *command),
        stdout=PIPE,
        stderr=STDOUT,
        text=True,
        errors="replace",
        env=FrozenOrderedDict((
            *environ.items(),
            ("SM_LSNES", lsnes),
            ("TMPDIR", str(temp)),
        )),
    ) as recorder:
        lines: IO[str] | None = recorder.stdout
        refusals = ("pad pin differs", "seed pin differs", "edit pin differs")
        faults = FrozenList(
            refusal
            for line in lines or ()
            for refusal in refusals
            if refusal in line
        )
        if recorder.wait():
            reason = next(iter(faults), "capture failed")
            message = f"{row}: {reason}"
            raise ValueError(message)


@final
@record
class Segment:
    row: str
    lock: Path
    data: Path
    tools: Path
    folder: Path

    def check(
        self, cases: ReadableSequence[str], *, bundle: Path, temp: Path
    ) -> int:
        rom = self.data / "sm.smc"
        cache = self.folder / "cache"
        command = corpus_command(
            FrozenList((str(self.tools / "oracle"),)),
            recording=Recording(
                lock=str(self.lock), rom=str(rom), bundle=str(bundle)
            ),
            cache=str(cache),
            row=self.row,
            watches=watch_sites(self.data / "cache" / self.row / "hits.txt"),
        )
        _ = stdout.write(f"Recording {self.row} in {self.folder}\n")
        _ = stdout.flush()
        capture(command, temp=temp, row=self.row)
        flags = FrozenList(arg for case in cases for arg in ("--case", case))
        receipt = self.folder / "receipt.toml"
        result = subprocess.run(
            (
                self.tools / "replay",
                "check",
                INDEX,
                "--baseline",
                BASELINE,
                *flags,
                "--rom",
                rom,
                "--cache",
                cache,
                "--native",
                self.data / "native",
                "--bundle",
                bundle,
                "--write",
                receipt,
            ),
            cwd=ROOT,
            check=False,
        )
        if receipt.exists():
            _ = stdout.write(f"Receipt: {receipt}\n")
        return result.returncode


def record_selected(
    cases: ReadableSequence[str], *, data: Path | None, bundle: Path | None
) -> int:
    if data is None:
        message = "Install replay data or set SM_REPLAY_DATA"
        raise ValueError(message)
    rom = data / "sm.smc"
    _ = cipher_env(rom)
    tools = build()
    row, lock = selected(tools, cases)
    out = ROOT / "target/recordings"
    out.mkdir(parents=True, exist_ok=True)
    folder = Path(mkdtemp(prefix=f"{row}-", dir=out))
    segment = Segment(row=row, lock=lock, data=data, tools=tools, folder=folder)
    extra = ("--bundle", str(bundle.resolve())) if bundle else ()
    invocation = join((
        "uv",
        "run",
        "--locked",
        "--project",
        "tools",
        "oracle",
        "record-case",
        *cases,
        *extra,
    ))
    _ = stdout.write(f"Reproduce: {invocation}\n")
    with TemporaryDirectory(dir=folder) as directory:
        temp = Path(directory)
        source = (
            bundle.resolve() if bundle else inputs(lock, folder=temp, rom=rom)
        )
        return segment.check(cases, bundle=source, temp=temp)


def run(args: ReadableSequence[str]) -> int:
    parser = ArgumentParser(prog="oracle record-case")
    _ = parser.add_argument("cases", nargs="+", metavar="CASE")
    _ = parser.add_argument(
        "--bundle",
        type=Path,
        help="use a previously unpacked recording input bundle",
    )
    options = parser.parse_args(args, namespace=Arguments())
    with held_installation(installed()) as data:
        result = catching(OSError, ValueError, CalledProcessError)(
            record_selected
        )(
            FrozenList(FrozenOrderedSet(options.cases)),
            data=data,
            bundle=options.bundle,
        )
    if isinstance(result, Err):
        _ = stderr.write(f"record-case: {result.error}\n")
        return 1
    return result.value
