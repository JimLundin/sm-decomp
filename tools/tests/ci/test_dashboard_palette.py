import math
import re
from importlib.resources import files
from typing import Final

import pytest
from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import ReadableMapping

WCAG_TEXT_FLOOR: Final = 4.5
WCAG_FOCUS_AND_MARK_FLOOR: Final = 3.0
PAIRS: Final = (
    *(
        (text, ground, WCAG_TEXT_FLOOR)
        for text in ("ink", "muted", "accent")
        for ground in ("paper", "panel", "wash")
    ),
    ("panel", "accent", WCAG_TEXT_FLOOR),
    ("played", "panel", WCAG_TEXT_FLOOR),
    ("stop", "panel", WCAG_TEXT_FLOOR),
    ("focus", "paper", WCAG_FOCUS_AND_MARK_FLOOR),
    ("focus", "panel", WCAG_FOCUS_AND_MARK_FLOOR),
    ("bar", "wash", WCAG_FOCUS_AND_MARK_FLOOR),
    *(
        (mark, "panel", WCAG_FOCUS_AND_MARK_FLOOR)
        for mark in ("bar", "played", "seeded", "stop")
    ),
)
HEX: Final = r"#[0-9a-f]{6}"
TOKEN: Final = re.compile(
    rf"--(?P<name>[a-z]+):\s*light-dark\(\s*(?P<light>{HEX}),\s*(?P<dark>{HEX})\s*\)"
)


def palette(scheme: str) -> ReadableMapping[str, str]:
    page = (files("sm_tools.ci.shell") / "report.html").read_text("utf-8")
    return FrozenOrderedDict(
        (str(token.group("name")), str(token.group(scheme)))
        for token in TOKEN.finditer(page)
    )


def linear(value: int) -> float:
    fraction = value / 255
    if fraction <= 0.04045:
        return fraction / 12.92
    return math.pow((fraction + 0.055) / 1.055, 2.4)


def luminance(colour: str) -> float:
    red, green, blue = (
        linear(int(colour[start : start + 2], 16)) for start in (1, 3, 5)
    )
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue


def contrast(first: str, second: str) -> float:
    darker, lighter = sorted((luminance(first), luminance(second)))
    return (lighter + 0.05) / (darker + 0.05)


def test_contrast_matches_known_extremes() -> None:
    assert contrast("#000000", "#ffffff") == pytest.approx(21)
    assert contrast("#777777", "#777777") == pytest.approx(1)


@pytest.mark.parametrize("scheme", FrozenList(("light", "dark")))
@pytest.mark.parametrize(("front", "ground", "floor"), PAIRS)
def test_dashboard_colours_hold_their_contrast_floor(
    scheme: str, front: str, ground: str, floor: float
) -> None:
    colours = palette(scheme)
    front_colour, ground_colour = colours.get(front), colours.get(ground)
    assert front_colour, f"{front} is not a token"
    assert ground_colour, f"{ground} is not a token"
    ratio = contrast(front_colour, ground_colour)
    assert ratio >= floor, f"{front} on {ground}: {ratio:.2f} < {floor}"
