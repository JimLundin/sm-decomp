from std.result import raised
from std.runtime import run
lazy from std.effect import Effect, Environment, Scope


def completed[T, E](task: Effect[T, E, Environment | Scope]) -> T:
    result = task > run(core_limit=1)
    return raised(result)
