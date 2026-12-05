# Dark dashboard preview for #1366

The project dashboard in its dark theme, built from main's published report at `e81795d00`
with the template in [`report.html`](../../../tools/src/sm_tools/ci/shell/report.html).
The page follows the system's colour scheme, and the Theme buttons in its header pin it to light
or dark for that viewer. The colour tokens and their contrast floors are held by
[`test_dashboard_palette.py`](../../../tools/tests/ci/test_dashboard_palette.py): text 4.5:1,
focus rings and chart marks 3:1, in both themes. The frontier, trend and timeline sections
(#1257, #1259, #1294) use the run-type tokens when they land.

## Desktop

![The dashboard header, totals, languages and code map in the dark theme](sm-1366-desktop-top.png)

![Replay progress in the dark theme](sm-1366-desktop-progress.png)

## Narrow screen

![The dashboard header and languages on a 390 px screen in the dark theme](sm-1366-narrow-top.png)

![Replay progress on a 390 px screen in the dark theme](sm-1366-narrow-progress.png)
