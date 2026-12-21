# Selected systems

[Example vectors](../../../scenarios/vectors/selected-systems.toml)

Area crate: `flow`.

Mechanisms: none

### SelectedSystems

- kind: mechanic
- summary: the selected producers run once and a failed visit stops the remaining visits.
- switch: none
- On a selected production advance, Play visits available selected Movement,
  Appearance, Camera, Progress, Audio and Projectiles in that sequence. Each
  admitted owner has one opportunity. The current scoped adapter's Audio
  opportunity includes touchdown publication when the input is a selected
  touchdown. Its Movement result is available first [R-touchdown-input,
  C-selected-touchdown].
- The selected Scene opportunity, if any, follows the selected room-system
  visits. Flow owns that Scene opportunity. Production carries the chosen
  owners and their inputs. The scope does not prescribe relative native order
  of independently imported observations [C-selected-all, C-selected-scene].
- An owner not selected is skipped. A refusal stops the remaining visits
  [C-selected-subset, C-selected-refuses]. The existing transaction installs
  owner State only after all selected operations succeed.
- A Scene-only selected advance visits the scene once and visits no scoped
  room owner. A stopped Flow mode independently leaves its continuous Play
  state unstepped.
- checked: oracle (R-touchdown-input); constructed (C-selected-touchdown,
  C-selected-all, C-selected-scene, C-selected-subset, C-selected-refuses).

The platform keeps its current checkpoint selection and validates the selected scope and the existing grouped Movement and Audio
admission before dispatch. Each owner keeps its existing borrowed input check.
It binds each selected room owner's existing dispatch token to the matching
named `Option<Turn>` field of `play::SelectedSystems<Turn>`. Play yields those
tokens in order. Flow owns `flow::SelectedFrame<Turn>`, which takes the Play
selection and one optional Scene token, and visits the Play sequence followed
by that Scene. Each visit receives the existing adapter and yields its
existing error. The platform needs no second schedule or error remapping.
