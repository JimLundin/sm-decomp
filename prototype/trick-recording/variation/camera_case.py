import shutil
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Literal, NotRequired, TypedDict, cast

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from camera import INDEX, ROOT, memory_at, project, require, toml_hash
from plan import effective_pads
from sm_tools.ci.shell.replay_data import sha256
from sm_tools.oracle.shell.record_case import capture
from tomli_w import dumps

INDEX_PATH = INDEX.relative_to(ROOT)
LOCK_PATH = Path("scenarios/locks/lsnes.toml")
RECIPE = Path(__file__).resolve().parents[1] / "camera.toml"
CAMERA_FACTS = (
    "camera.view.x.pixel",
    "camera.view.x.fraction",
    "camera.view.y.pixel",
    "camera.view.y.fraction",
    "camera.remembered.x.pixel",
    "camera.remembered.x.fraction",
    "camera.remembered.y.pixel",
    "camera.remembered.y.fraction",
    "camera.vertical-fraction",
)
Status = Literal["match", "difference", "unsupported", "insufficient-evidence"]


class SourceRow(TypedDict):
    id: str
    start: str
    seed_record: str
    frames: int
    pads: str


class CameraEdit(TypedDict):
    edit_samples: list[int]


class CameraRecipe(TypedDict):
    case: str
    control_row: str
    candidate_row: str
    candidate_pad_sha256: str
    preceding_record_sha256: str
    edit: CameraEdit


class OriginalCut(TypedDict):
    cut: int
    changes: dict[str, str]


class CaseManifest(TypedDict):
    cases: list[str]
    input_sha256: str
    reference_sha256: str
    recording_sha256: str
    files: dict[str, str]
    original: list[OriginalCut]


class ReplayOutcome(TypedDict):
    status: str
    cut: NotRequired[int]
    field: NotRequired[str]
    dependency: NotRequired[str]
    source: NotRequired[str]


class ReplayCase(TypedDict):
    id: str
    end_cut: int
    counts: dict[str, int]
    observation_sha256: str
    outcome: ReplayOutcome


class ReplayReceipt(TypedDict):
    cases: list[ReplayCase]


@dataclass(frozen=True)
class CutResult:
    status: Status
    cut: int
    field: str | None = None
    reason: str | None = None
    observation_sha256: str | None = None
    counts: dict[str, int] | None = None


@dataclass(frozen=True)
class CameraResult:
    status: Status
    cut: int | None
    field: str | None
    reason: str | None
    folder: Path
    input_sha256: str
    reference_sha256: str
    recording_sha256: str
    cuts: tuple[CutResult, ...]
    original: list[OriginalCut]


def source_row(recipe: CameraRecipe) -> SourceRow:
    rows = tomllib.loads((ROOT / LOCK_PATH).read_text())["row"]
    return next(
        cast(SourceRow, row) for row in rows if row["id"] == recipe["control_row"]
    )


def read_inputs(
    source: Path, recipe: CameraRecipe, row: SourceRow
) -> tuple[bytes, bytes]:
    stocks = (source / "pads" / f"{recipe['control_row']}.pads").read_bytes()
    edited = (source / "pads" / f"{recipe['candidate_row']}.pads").read_bytes()
    require(
        toml_hash(stocks) == row["pads"]
        and toml_hash(edited) == recipe["candidate_pad_sha256"],
        "camera input pins differ",
    )
    return stocks, edited


def inputs(source: Path) -> tuple[bytes, bytes]:
    recipe = cast(CameraRecipe, tomllib.loads(RECIPE.read_text()))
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
        (seed.with_suffix(".record"), recipe["preceding_record_sha256"]),
    ):
        original = source / part
        require(sha256(original) == digest, "camera start pin differs")
        target = folder / part
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(original, target)
    identity = recipe["candidate_row"]
    folder.joinpath("pads").mkdir()
    bounded = b"".join(pads.splitlines(keepends=True)[: end + 2])
    folder.joinpath("pads", f"{identity}.pads").write_bytes(bounded)
    header = (ROOT / LOCK_PATH).read_text().split("bundles =", 1)[0]
    lock_path = folder / LOCK_PATH
    lock_path.parent.mkdir(parents=True)
    lock_path.write_text(
        header
        + f'\n[[row]]\nid = "{identity}"\nstart = "{row["start"]}"\n'
        + f'seed_record = "{row["seed_record"]}"\npads = "{toml_hash(bounded)}"\n'
        + f"frames = {end + 1}\n"
    )
    return lock_path


def catalogue(
    folder: Path, recipe: CameraRecipe, cache: Path, start: int, end: int
) -> tuple[list[str], str, list[OriginalCut]]:
    index = tomllib.loads(INDEX.read_text())
    original = next(case for case in index["case"] if case["id"] == recipe["case"])
    witness = original["ordinary_witness"]
    row = recipe["candidate_row"]
    require(original["row"] == recipe["control_row"], "camera catalogue source differs")
    cases = []
    values = bytearray()
    observations: list[OriginalCut] = []
    before, wram_len, _, _ = memory_at(cache / row, start - 1)
    for cut in range(start, end + 1):
        cases.append(
            {
                **original,
                "id": f"{recipe['case']}-{cut}",
                "row": row,
                "start": {**original["start"], "frame": cut - 1},
                "end": {**original["end"], "cut_inclusive": cut},
                "ordinary_witness": {
                    **witness,
                    "source": {
                        **witness["source"],
                        "row": row,
                        "cut": cut,
                        "preceding_wram_sha256": toml_hash(before[:wram_len]),
                    },
                },
            }
        )
        after, after_wram_len, _, _ = memory_at(cache / row, cut)
        prior_values, current_values = project(before), project(after)
        observations.append(
            {
                "cut": cut,
                "changes": {
                    field: toml_hash(prior + current)
                    for field, prior, current in zip(
                        CAMERA_FACTS, prior_values, current_values, strict=True
                    )
                    if prior != current
                },
            }
        )
        values.extend(b"".join(current_values))
        before, wram_len = after, after_wram_len
    index["case"] = cases
    index_path = folder / INDEX_PATH
    index_path.parent.mkdir(parents=True)
    index_path.write_text(dumps(index))
    return [str(case["id"]) for case in cases], toml_hash(values), observations


def verdict(case: ReplayCase) -> CutResult:
    outcome = case["outcome"]
    cut = outcome.get("cut", case["end_cut"])
    match outcome["status"]:
        case "pass":
            counts = case["counts"]
            if counts["cuts"] != 1 or counts["fields"] != len(CAMERA_FACTS):
                return CutResult(
                    "insufficient-evidence", cut, reason="camera comparison coverage"
                )
            return CutResult(
                "match",
                cut,
                observation_sha256=case["observation_sha256"],
                counts=counts,
            )
        case "difference":
            return CutResult("difference", cut, outcome["field"])
        case "unsupported":
            return CutResult("unsupported", cut, reason=outcome["dependency"])
        case "data-failure":
            return CutResult("insufficient-evidence", cut, reason=outcome["source"])
        case "checkpoint-failure":
            return CutResult("insufficient-evidence", cut, reason="checkpoint failure")
        case _:
            raise ValueError("unknown camera replay outcome")


def replay_case(folder: Path, data: Path, replay: Path) -> CameraResult:
    folder = folder.resolve()
    manifest = cast(CaseManifest, tomllib.loads((folder / "case.toml").read_text()))
    for name, digest in manifest["files"].items():
        part = folder / name
        require(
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
                manifest["recording_sha256"],
                (),
                manifest["original"],
            )
        receipt = cast(ReplayReceipt, tomllib.loads(path.read_text()))
    reports = {case["id"]: case for case in receipt["cases"]}
    require(
        len(reports) == len(receipt["cases"])
        and set(reports) == set(manifest["cases"]),
        "camera replay receipt cases differ",
    )
    cuts = tuple(verdict(reports[name]) for name in manifest["cases"])
    match_only = all(case["outcome"]["status"] == "pass" for case in reports.values())
    require((completed.returncode == 0) == match_only, "camera replay exit differs")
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
        manifest["recording_sha256"],
        cuts,
        manifest["original"],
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
    recipe = cast(CameraRecipe, tomllib.loads(RECIPE.read_text()))
    row = source_row(recipe)
    first, stop = recipe["edit"]["edit_samples"]
    require(0 <= duration <= stop - first, "camera edit duration outside recipe")
    require(
        first + duration < start <= end < row["frames"], "camera window outside recipe"
    )
    stock, edited = read_inputs(source, recipe, row)
    effective = effective_pads(stock, edited, first, duration)
    folder = output.resolve()
    folder.mkdir(parents=True, mode=0o700)
    lock = prepare_capture(source, folder, recipe, row, effective, end)
    cache = folder / "cache"
    identity = recipe["candidate_row"]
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
    cases, reference_sha256, observations = catalogue(folder, recipe, cache, start, end)
    manifest: CaseManifest = {
        "cases": cases,
        "original": observations,
        "input_sha256": toml_hash(effective),
        "reference_sha256": reference_sha256,
        "recording_sha256": sha256(cache / identity / "lean.bin"),
        "files": {
            str(part.relative_to(folder)): sha256(part)
            for part in sorted(folder.rglob("*"))
            if part.is_file()
        },
    }
    (folder / "case.toml").write_text(dumps(manifest))
    return replay_case(folder, data, replay or tools / "replay")
