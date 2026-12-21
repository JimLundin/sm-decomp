# Passage jump history

[Example vectors](../../../scenarios/vectors/passage-jump-history.toml)

## Header

Area crate: `play`.

Mechanisms: none

## Entries

### PassageJumpHistory

- kind: timing
- summary: a passage can sample the jump button while movement and pose choice hold.
- switch: none
- A cut that starts fresh work while the new room brightens → offer one
  history-writing visit, including when fade progress and picture publication are
  held [R-brightening-start, R-brightening-release, C-brightening-start].
- A continuation in brightening → offer no new visit, including when a pending
  picture publishes or the fade advances [R-brightening-continuation, C-brightening-hold].
- A passage in another phase → offer the visit when its room activity includes
  `rooms::doors::Activity::Drawn`. Otherwise hold the history
  [R-darkening-draw, R-last-darkening-hold, C-other-draw, C-other-hold].
- The visit supplies the sampled jump to [Jumping](../samus/samus-movement.md#jumping).
  Movement and pose choice stay with their existing owners. The schedule uses the
  phase the cut starts in, `session::modes::WorkStart` and the room's draw activity.
  The sprite encoder's result has no role in the visit.
- checked: oracle and constructed.
