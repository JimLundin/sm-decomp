from time import monotonic
lazy from collections.abc import Callable


def timer(clock: Callable[[], float] = monotonic) -> Callable[[], float]:
    started = clock()

    def elapsed() -> float:
        return clock() - started

    return elapsed
