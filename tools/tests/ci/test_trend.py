from hypothesis import given
from hypothesis.strategies import integers

from sm_tools.ci.core.trend import Figures, figures_line, noted
from sm_tools.ci.shell.trend import measured
from sm_tools.shell.checkout import ROOT


@given(integers(0, 10**6), integers(0, 10**6), integers(0, 10**6))
def test_a_figures_line_reads_back_as_its_figures(
    held: int, alone: int, decisions: int
) -> None:
    figures = Figures(held=held, alone=alone, decisions=decisions)
    assert noted(f"rust lint game\n{figures_line(figures)}\n") == figures


def test_a_note_without_figures_is_unmeasured() -> None:
    assert noted("rust lint game\nfigures held=1\n") is None
    assert noted("") is None


def test_the_repository_measures_its_own_figures() -> None:
    figures = measured(ROOT)
    assert figures.decisions > 0
    assert figures.alone <= figures.held
