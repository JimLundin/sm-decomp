lazy from std.collections import ReadableSequence

lazy from sm_tools.repository.core.data import Admitted
lazy from sm_tools.repository.core.progress import Progress


def percent(frames: int, *, total: int) -> str:
    if frames <= 0 or total <= 0:
        tenths = 0
    elif frames >= total:
        tenths = 1000
    else:
        tenths = min(max(frames * 1000 // total, 1), 999)
    return f"{tenths // 10}.{tenths % 10}%"


def held_alone(
    progress: Progress, *, admitted: ReadableSequence[Admitted]
) -> tuple[int, int]:
    borrowed = any(entry.kind == "borrowed" for entry in admitted)
    held = progress.from_power_on
    return held, 0 if borrowed else held
