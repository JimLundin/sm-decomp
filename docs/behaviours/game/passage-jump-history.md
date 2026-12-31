# Passage jump history

[Example vectors](../../../scenarios/vectors/passage-jump-history.toml)

## Header

Area crate: `play`.

Mechanisms: none

The shared visit is `play::JumpHistoryVisit`. It supplies
`player::controls::ControllerSample` to Player for both histories.

## Entries

### PassageJumpHistory

- kind: timing
- summary: a passage can sample the jump button while movement and pose choice hold.
- switch: none
- A cut that starts fresh work while the new room brightens → offer one
  history-writing visit, including when fade progress and picture publication are
  held [R-brightening-start, R-brightening-release, C-brightening-start,
  C-controls-before-publication].
- A continuation in brightening → offer no new visit, including when a pending
  picture publishes or the fade advances
  [R-brightening-continuation, C-brightening-hold, C-controls-publication-only].
- A passage in another phase → offer the visit when its room activity includes
  `rooms::doors::Activity::Drawn`. Otherwise hold the history
  [R-darkening-draw, R-last-darkening-hold, C-other-draw, C-other-hold,
  R-controls-quieting, R-controls-darkening].
- The visit supplies the sampled jump to [Jumping](../samus/samus-movement.md#jumping).
  Movement and pose choice stay with their existing owners. The schedule uses the
  phase the cut starts in, `session::modes::WorkStart` and the room's draw activity.
  The sprite encoder's result has no role in the visit.
- checked: oracle and constructed.

The same visit supplies the physical controller sample to Player's
[DrawnControls](../samus/samus-movement.md#drawncontrols). Offer the visit once for both
histories. A held visit preserves both. A fresh brightening visit can write while
hardware publication is pending and a brightening continuation can publish without a
second write [C-controls-before-publication, C-controls-publication-only].
The brightening examples check the work grant with both draw reports. Game checks
when the picture appears. The quieting and darkening draws supply both histories
[R-controls-quieting, R-controls-darkening]. The changed jump binding during
passage is outside these observations.
The existing Player controller sample exchange carries the held and newly pressed sets.
