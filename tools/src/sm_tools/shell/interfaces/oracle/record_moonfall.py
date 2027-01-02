import hashlib
from pathlib import Path
from shutil import copyfile
from sys import stdout
from typing import Final, Protocol, TypedDict

from std.codec import TomlValue
from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence
from std.record import amend, to
from std.result import Err, catching, raised

from sm_tools.core.ci.replay_data import ROW
from sm_tools.core.oracle.moonfall import (
    WORDS,
    Motion,
    Window,
    descent,
    observations,
)
from sm_tools.core.oracle.movie_inputs import combined, inputs_text, pressed_bit
from sm_tools.core.oracle.raw_record import Streams, full_refusal
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    is_file,
    read_bytes,
)
from sm_tools.shell.application.process import foreground
from sm_tools.shell.application.repository.progress import read_movie
from sm_tools.shell.application.repository_data import (
    BaselineRow,
    IndexRow,
    LockRowId,
    ReplayIndex,
    read,
)
from sm_tools.shell.interfaces.ci.replay_data import sha256
from sm_tools.shell.interfaces.oracle.movie_inputs import load
from sm_tools.shell.interfaces.oracle.native_pair import Lock
from sm_tools.shell.interfaces.oracle.recording import (
    INDEX,
    ReplayCatalogue,
    Segment,
    build,
    capture,
    private_run,
    write_lock,
    write_toml,
)

RECIPE: Final = ROOT / "scenarios/replay/authoring/ceres-moonfall.toml"
LOCK: Final = ROOT / "scenarios/locks/lsnes.toml"
WATCH: Final = "91f36e"


class Recipe(TypedDict, closed=True):
    movie: str
    source_row: LockRowId
    source_first: int
    shoot_chord: FrozenList[str]
    jump_button: str
    window: Window
    case: IndexRow
    baseline: BaselineRow


def verified_movie(
    movie: Path,
    *,
    rom: Path,
    recipe: Recipe,
) -> FrozenList[int]:
    entry = read_movie(ROOT, recipe.get("movie"))
    if sha256(movie) != entry.get("sha256"):
        message = "movie archive pin differs"
        raise ValueError(message)
    if sha256(rom) != entry.get("rom_sha256"):
        message = "ROM pin differs from the movie manifest"
        raise ValueError(message)
    samples = load(movie, rom=rom)
    if len(samples) != entry.get("frames"):
        message = "movie sample count differs"
        raise ValueError(message)
    [stock] = FrozenList.of(
        row
        for row in read(LOCK, schema=Lock).get("row")
        if row.get("id") == recipe.get("source_row")
    )
    start = recipe.get("source_first")
    pads = inputs_text(samples[start : start + stock.get("frames") + 1]).encode(
        "ascii"
    )
    if hashlib.sha256(pads).hexdigest() != stock.get("pads"):
        message = "movie pads differ from the original Ceres row"
        raise ValueError(message)
    check_trigger(samples, recipe=recipe)
    return samples


def sample_at(samples: OrderedSequence[int], index: int) -> int:
    match samples[index : index + 1]:
        case [buttons]:
            return buttons
        case _:
            message = "movie cuts outside capture"
            raise ValueError(message)


def check_trigger(samples: OrderedSequence[int], *, recipe: Recipe) -> None:
    start = recipe.get("source_first")
    window = recipe.get("window")
    first, jump = window.first_cut, window.jump_cut
    if not (
        window.ordered()
        and 0 <= start < first
        and window.end_cut < len(samples) - 1
    ):
        message = "movie cuts outside capture"
        raise ValueError(message)
    chord = combined(
        FrozenList.of(
            raised(pressed_bit(f"P1 {name}"))
            for name in recipe.get("shoot_chord")
        )
    )
    held = sample_at(samples, first)
    pressed = sample_at(samples, jump)
    button = raised(pressed_bit(f"P1 {recipe.get('jump_button')}"))
    if held & chord != chord or held & button or not pressed & button:
        message = "moonwalk and fresh jump trigger differs"
        raise ValueError(message)


class Capture(Protocol):
    def __call__(
        self,
        command: OrderedSequence[str],
        *,
        temp: Path,
        row: str,
    ) -> str: ...


class CheckpointSource(Protocol):
    @property
    def row(self) -> str: ...

    @property
    def folder(self) -> Path: ...

    @property
    def tools(self) -> Path: ...

    @property
    def data(self) -> Path: ...


def checkpoints(
    run: CheckpointSource,
    *,
    samples: OrderedSequence[int],
    start: int,
    first: int,
    record: Capture = capture,
) -> tuple[Path, Path]:
    folder = run.folder / "checkpoints"
    ensure_directory(folder)
    pads = run.folder / "source.pads"
    text = inputs_text(FrozenList.of(samples[: first + 2]))
    _ = file_task(
        pads.write_text,
        text,
        encoding="ascii",
    )
    table = run.folder / "seeds.toml"
    seeds = FrozenList.of(
        FrozenOrderedDict.of({
            "room_index": index,
            "room": "DF45",
            "movie_frame": cut,
        })
        for index, cut in enumerate((start, first))
    )
    document: FrozenOrderedDict[str, TomlValue] = FrozenOrderedDict.of({
        "seed": seeds
    })
    raised(write_toml(table, document))
    _ = record(
        FrozenList(
            str(run.tools / "oracle"),
            "movie",
            str(run.data / "sm.smc"),
            str(pads),
            "--frames",
            str(first + 1),
            "--native-seeds",
            str(table),
            str(folder),
            "--no-memories",
            "--streams",
        ),
        temp=run.folder,
        row=run.row,
    )
    source, target = folder / "0000.lss", folder / "0001.lss"
    for seed in (source, target):
        if not is_file(seed):
            message = f"{seed}: missing saved checkpoint"
            raise ValueError(message)
        path = seed.with_suffix(".record")
        if refusal := full_refusal(
            read_bytes(path), streams=Streams.PPU_AND_APU
        ):
            message = f"{path}: {refusal}"
            raise ValueError(message)
    return source, target


def segment(
    run: Segment,
    name: str,
    *,
    seed: Path,
    samples: OrderedSequence[int],
) -> Segment:
    folder = run.folder / name
    target = folder / "seeds" / run.row / seed.name
    ensure_directory(target.parent)
    for suffix in (".lss", ".record"):
        _ = file_task(
            copyfile, seed.with_suffix(suffix), target.with_suffix(suffix)
        )
    pads = inputs_text(samples).encode("ascii")
    path = folder / "pads" / f"{run.row}.pads"
    ensure_directory(path.parent)
    _ = file_task(path.write_bytes, pads)
    lock = write_lock(
        folder / "lsnes.toml",
        template=run.lock,
        rows=FrozenList(
            FrozenOrderedDict.of({
                "id": run.row,
                "start": f"{run.row}:{int(seed.stem)}",
                "seed_record": sha256(target),
                "pads": hashlib.sha256(pads).hexdigest(),
                "frames": len(samples) - 1,
            })
        ),
    )
    return amend(run, to(Segment, lock=lock, folder=folder))


def trace(run: Segment, *, count: int) -> FrozenList[Motion]:
    text = run.record(
        bundle=run.folder,
        temp=run.folder,
        watches=WATCH,
        words=",".join(WORDS),
    )
    return raised(observations(text, count=count))


def replay(segment: Segment, recipe: Recipe) -> int:
    index = segment.folder / "index.toml"
    window = recipe.get("window")
    last = window.end_cut - window.first_cut
    selected = recipe.get("case")
    case = FrozenOrderedDict.of({
        **selected,
        "start": FrozenOrderedDict.of({"source": "cache-cut", "frame": 0}),
        "end": FrozenOrderedDict.of({"cut_inclusive": last}),
    })
    document: FrozenOrderedDict[str, TomlValue] = FrozenOrderedDict.of({
        **read(INDEX, schema=ReplayIndex),
        "lock": str(segment.lock),
        "case": FrozenList(case),
    })
    raised(
        write_toml(
            index,
            document,
        )
    )
    baseline = segment.folder / "baseline.toml"
    floor: FrozenOrderedDict[str, TomlValue] = FrozenOrderedDict.of({
        "format": 1,
        "index_sha256": sha256(index),
        "case": FrozenList(recipe.get("baseline")),
    })
    raised(write_toml(baseline, floor))
    return segment.replay(
        FrozenList(selected.get("id")),
        bundle=segment.folder,
        receipt="replay.toml",
        catalogue=ReplayCatalogue(index=index, baseline=baseline),
    )


def record(movie: Path, *, data: Path) -> int:
    recipe = read(RECIPE, schema=Recipe)
    selected = recipe.get("case")
    match selected.get("row"):
        case str(row) if ROW.fullmatch(row):
            pass
        case _:
            message = "invalid moonfall recording row"
            raise ValueError(message)
    samples = verified_movie(movie, rom=data / "sm.smc", recipe=recipe)
    run = Segment(
        row=row,
        lock=LOCK,
        data=data,
        tools=build(oracle_example="compare_rebased"),
        folder=private_run(row),
    )
    control, pixels = capture_pair(run, samples=samples, recipe=recipe)
    window = recipe.get("window")
    end, spin = window.end_cut, window.spin_cut
    threshold = window.minimum_descent_pixels
    _ = stdout.write(
        f"First {threshold} px descent was {pixels:.6f} px at cut {end}\n"
    )
    _ = stdout.write(
        f"Without Jump, Samus stood at cut {spin}. The original lock refused the changed pad.\n"
    )
    return replay(control, recipe)


def capture_pair(
    run: Segment,
    *,
    samples: OrderedSequence[int],
    recipe: Recipe,
) -> tuple[Segment, float]:
    window = recipe.get("window")
    first, end = window.first_cut, window.end_cut
    start = recipe.get("source_first")
    source_seed, seed = checkpoints(
        run, samples=samples, start=start, first=first
    )
    source = segment(
        run,
        "source",
        seed=source_seed,
        samples=FrozenList.of(samples[start : end + 2]),
    )
    _ = source.record(
        bundle=source.folder,
        temp=source.folder,
        watches=WATCH,
    )
    original = samples[first : end + 2]
    control = segment(
        run, "control", seed=seed, samples=FrozenList.of(original)
    )
    reference = trace(control, count=end - first + 1)
    _ = foreground(
        FrozenList(
            str(run.tools / "examples/compare_rebased"),
            str(source.folder),
            str(control.folder),
            str(first - start),
            str(seed.with_suffix(".record")),
            run.row,
            run.row,
            WATCH,
            "--stock-only",
        ),
        check=True,
    )
    without_jump = changed_trace(
        run,
        control=control,
        original=FrozenList.of(original),
        seed=seed,
        recipe=recipe,
    )
    return control, raised(
        descent(
            window,
            control=reference,
            without_jump=without_jump[: window.spin_cut - first + 1],
        )
    )


def changed_trace(
    run: Segment,
    *,
    control: Segment,
    original: OrderedSequence[int],
    seed: Path,
    recipe: Recipe,
) -> FrozenList[Motion]:
    window = recipe.get("window")
    first = window.first_cut
    count = len(original) - 1
    jump = window.jump_cut - first
    button = raised(pressed_bit(f"P1 {recipe.get('jump_button')}"))
    changed = FrozenList.of(
        sample & ~button if cut == jump else sample
        for cut, sample in enumerate(original)
    )
    miss = segment(run, "without-jump", seed=seed, samples=changed)
    match catching(ValueError)(trace)(
        amend(miss, to(Segment, lock=control.lock)), count=count
    ):
        case Err(error) if str(error) == f"{run.row}: pad pin differs":
            return trace(miss, count=count)
        case _:
            message = "expected the original lock to refuse the changed pad"
            raise ValueError(message)
