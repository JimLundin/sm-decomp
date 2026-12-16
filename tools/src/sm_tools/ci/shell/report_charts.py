from itertools import groupby
from typing import Final, final, override

from markdown_it.renderer import RendererHTML
from std.collections import FrozenList, FrozenOrderedDict
lazy from markdown_it.token import Token
lazy from markdown_it.utils import EnvType, OptionsDict
lazy from std.collections import ReadableSequence

from sm_tools.ci.core.codebase import (
    BAND,
    FROM_A_SEED,
    NEXT_BAND,
    NOT_PLAYED,
    PLAYED_BORROWING,
    STOPPED,
    UNHELD,
)
from sm_tools.ci.core.trend import LEVELS

MARKS: Final = FrozenOrderedDict.of({
    **{glyph: f"level-{level}" for level, glyph in enumerate(LEVELS, 1)},
    FROM_A_SEED: "seeded",
    PLAYED_BORROWING: "borrowed",
    STOPPED: "stop",
    UNHELD: "empty",
    NOT_PLAYED: "empty",
    "━": "place",
    BAND: "upper",
    NEXT_BAND: "lower",
})


@final
class ReportRenderer(RendererHTML):
    @override
    def code_inline(
        self,
        tokens: ReadableSequence[Token],
        idx: int,
        options: OptionsDict,
        env: EnvType,
    ) -> str:
        (token,) = tokens[idx : idx + 1]
        marks = FrozenList(map(MARKS.get, token.content))
        if not marks or None in marks:
            return super().code_inline((token,), 0, options, env)
        segments = "".join(
            f'<i class="{mark}" style="flex-grow:{sum(1 for _ in group)}"></i>'
            for mark, group in groupby(marks)
        )
        size = "key" if len(marks) == 1 else "plot"
        return (
            f'<span class="chart {size}" aria-hidden="true">{segments}</span>'
        )
