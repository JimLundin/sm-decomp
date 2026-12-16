import shutil
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from importlib import import_module
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Literal, TypedDict

import msgspec
from plan import effective_pads
from sm_tools.ci.shell.replay_data import sha256
from sm_tools.oracle.shell.record_case import INDEX, ROOT, capture
from tomli_w import dumps

PROTOTYPE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROTOTYPE))
camera = import_module("camera")

INDEX_PATH = INDEX.relative_to(ROOT)
LOCK_PATH = Path("scenarios/locks/lsnes.toml")
RECIPE = PROTOTYPE / "camera.toml"
Status = Literal["match", "difference", "unsupported", "insufficient-evidence"]


class SourceRow(TypedDict):
    id: str
    start: str
    seed_record: str
    frames: int
    pads: str


class CameraEdit(msgspec.Struct, frozen=True):
    edit_samples: tuple[int, int]


class CameraRecipe(msgspec.Struct, frozen=True):
    case: str
    control_row: str
    candidate_row: str
    candidate_pad_sha256: str
    preceding_record_sha256: str
    edit: CameraEdit


class CaseManifest(TypedDict):
    cases: list[str]
    input_sha256: str
    reference_sha256: str
    files: dict[str, str]


class ReplayOutcome(msgspec.Struct, frozen=True):
    status: str
    cut: int | None = None
    field: str | None = None
    dependency: str | None = None
    source: str | None = None


class ReplayCase(msgspec.Struct, frozen=True):
    id: str
    end_cut: int
    outcome: ReplayOutcome


class ReplayReceipt(msgspec.Struct, frozen=True):
    cases: list[ReplayCase]


@dataclass(frozen=True)
class CutResult:
    status: Status
    cut: int
    field: str | None = None
    reason: str | None = None


@dataclass(frozen=True)
class CameraResult:
    status: Status
    cut: int | None
    field: str | None
    reason: str | None
    folder: Path
    input_sha256: str
    reference_sha256: str
    cuts: tuple[CutResult, ...]


def source_row(recipe: CameraRecipe) -> SourceRow:
    rows = tomllib.loads((ROOT / LOCK_PATH).read_text())["row"]
    for row in rows:
        if row["id"] == recipe.control_row:
            camera.require("seed_words" not in row, "camera requires an unedited seed")
            return msgspec.convert(row, SourceRow)
    raise ValueError("camera control row missing")


def read_inputs(
    source: Path, recipe: CameraRecipe, row: SourceRow
) -> tuple[bytes, bytes]:
    stocks = (source / "pads" / f"{recipe.control_row}.pads").read_bytes()
    edited = (source / "pads" / f"{recipe.candidate_row}.pads").read_bytes()
    camera.require(
        camera.toml_hash(stocks) == row["pads"]
        and camera.toml_hash(edited) == recipe.candidate_pad_sha256,
        "camera input pins differ",
    )
    return stocks, edited


def inputs(source: Path) -> tuple[bytes, bytes]:
    recipe = msgspec.toml.decode(RECIPE.read_bytes(), type=CameraRecipe)
    return read_inputs(source, recipe, source_row(recipe))


def prepare_capture(
    source: Path,
    folder: Path,
    recipe: CameraRecipe,
    row: SourceRow,
    pads: bytes,
    end: int,
) -> Path:
    name, number = row["start"].split(":")
    seed = Path("seeds") / name / f"{int(number):04d}.lss"
    for part, digest in (
        (seed, row["seed_record"]),
        (seed.with_suffix(".record"), recipe.preceding_record_sha256),
    ):
        original = source / part
        camera.require(sha256(original) == digest, "camera start pin differs")
        target = folder / part
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(original, target)
    identity = recipe.candidate_row
    folder.joinpath("pads").mkdir()
    bounded = b"".join(pads.splitlines(keepends=True)[: end + 2])
    folder.joinpath("pads", f"{identity}.pads").write_bytes(bounded)
    header = (ROOT / LOCK_PATH).read_text().split("bundles =", 1)[0]
    lock_path = folder / LOCK_PATH
    lock_path.parent.mkdir(parents=True)
    lock_path.write_text(
        header
        + f'\n[[row]]\nid = "{identity}"\nstart = "{row["start"]}"\n'
        + f'seed_record = "{row["seed_record"]}"\n'
        + f'pads = "{camera.toml_hash(bounded)}"\nframes = {end + 1}\n'
    )
    return lock_path


def catalogue(
    folder: Path, recipe: CameraRecipe, cache: Path, start: int, end: int
) -> tuple[list[str], str]:
    index = tomllib.loads(INDEX.read_text())
    original = next(case for case in index["case"] if case["id"] == recipe.case)
    row = recipe.candidate_row
    camera.require(
        original["row"] == recipe.control_row, "camera catalogue source differs"
    )
    cases = []
    values = bytearray()
    before, wram_len, _, _ = camera.memory_at(cache / row, start - 1)
    for cut in range(start, end + 1):
        cases.append(
            camera.camera_witness(
                original, f"{recipe.case}-{cut}", row, cut, before[:wram_len]
            )
        )
        before, wram_len, _, _ = camera.memory_at(cache / row, cut)
        values.extend(b"".join(camera.project(before)))
    index["case"] = cases
    index_path = folder / INDEX_PATH
    index_path.parent.mkdir(parents=True)
    index_path.write_text(dumps(index))
    return [case["id"] for case in cases], camera.toml_hash(values)


def verdict(case: ReplayCase) -> CutResult:
    outcome = case.outcome
    cut = outcome.cut if outcome.cut is not None else case.end_cut
    match outcome.status:
        case "pass":
            return CutResult("match", cut)
        case "difference" if outcome.field is not None:
            return CutResult("difference", cut, outcome.field)
        case "unsupported":
            return CutResult("unsupported", cut, reason=outcome.dependency)
        case "data-failure":
            return CutResult("insufficient-evidence", cut, reason=outcome.source)
        case "checkpoint-failure":
            return CutResult("insufficient-evidence", cut, reason="checkpoint failure")
        case _:
            raise ValueError("unknown camera replay outcome")


def replay_case(folder: Path, data: Path, replay: Path) -> CameraResult:
    folder = folder.resolve()
    manifest = msgspec.toml.decode(
        (folder / "case.toml").read_bytes(), type=CaseManifest
    )
    for name, digest in manifest["files"].items():
        part = folder / name
        camera.require(
            part.resolve().is_relative_to(folder) and sha256(part) == digest,
            "camera recording artifact pin differs",
        )
    case_flags = [part for name in manifest["cases"] for part in ("--case", name)]
    with TemporaryDirectory(dir=folder.parent) as temporary:
        path = Path(temporary) / "receipt.toml"
        completed = subprocess.run(
            [
                replay.resolve(),
                "run",
                INDEX_PATH,
                *case_flags,
                "--rom",
                data.resolve() / "sm.smc",
                "--cache",
                "cache",
                "--native",
                data.resolve() / "native",
                "--bundle",
                ".",
                "--write",
                path,
            ],
            cwd=folder,
            check=False,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        if not path.is_file():
            return CameraResult(
                "insufficient-evidence",
                None,
                None,
                "replay did not produce a receipt",
                folder,
                manifest["input_sha256"],
                manifest["reference_sha256"],
                (),
            )
        receipt = msgspec.toml.decode(path.read_bytes(), type=ReplayReceipt)
    reports = {case.id: case for case in receipt.cases}
    declared = manifest["cases"]
    camera.require(
        len(reports) == len(receipt.cases) == len(declared)
        and set(reports) == set(declared),
        "camera replay receipt cases differ",
    )
    cuts = tuple(verdict(reports[name]) for name in declared)
    match_only = all(cut.status == "match" for cut in cuts)
    camera.require(
        (completed.returncode == 0) == match_only, "camera replay exit differs"
    )
    first = next((cut for cut in cuts if cut.status == "difference"), None)
    if first is None:
        first = next((cut for cut in cuts if cut.status != "match"), None)
    return CameraResult(
        "match" if first is None else first.status,
        None if first is None else first.cut,
        None if first is None else first.field,
        None if first is None else first.reason,
        folder,
        manifest["input_sha256"],
        manifest["reference_sha256"],
        cuts,
    )


def check(
    source: Path,
    output: Path,
    data: Path,
    tools: Path,
    duration: int,
    start: int,
    end: int,
    replay: Path | None = None,
) -> CameraResult:
    recipe = msgspec.toml.decode(RECIPE.read_bytes(), type=CameraRecipe)
    row = source_row(recipe)
    first, stop = recipe.edit.edit_samples
    camera.require(0 <= duration <= stop - first, "camera edit duration outside recipe")
    camera.require(
        first + duration <= start - 1 <= end - 1 < row["frames"] - 1,
        "camera window outside recipe",
    )
    stock, edited = read_inputs(source, recipe, row)
    effective = effective_pads(stock, edited, first, duration)
    folder = output.resolve()
    folder.mkdir(parents=True, mode=0o700)
    lock = prepare_capture(source, folder, recipe, row, effective, end)
    cache = folder / "cache"
    identity = recipe.candidate_row
    with TemporaryDirectory(dir=folder) as temporary:
        capture(
            [
                str(tools.resolve() / "oracle"),
                "corpus",
                str(data.resolve() / "sm.smc"),
                str(lock),
                str(folder),
                "--only",
                identity,
                "--cache",
                str(cache),
            ],
            temp=Path(temporary),
            row=identity,
        )
    cases, reference_sha256 = catalogue(folder, recipe, cache, start, end)
    manifest: CaseManifest = {
        "cases": cases,
        "input_sha256": camera.toml_hash(effective),
        "reference_sha256": reference_sha256,
        "files": {
            str(part.relative_to(folder)): sha256(part)
            for part in sorted(folder.rglob("*"))
            if part.is_file()
        },
    }
    (folder / "case.toml").write_text(dumps(manifest))
    return replay_case(folder, data, replay or tools / "replay")
