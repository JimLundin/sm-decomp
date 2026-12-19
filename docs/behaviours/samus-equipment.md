# Samus’s suit and spin

Mechanisms: types::suit

Vectors are in [samus-equipment.toml](../../scenarios/vectors/samus-equipment.toml).

## Header

**Scope.** Player and Rooms use `types::suit::Suit`
and its selector under
[MODEL 43](cleanroom/MODEL.md#1-the-goal-and-what-is-exact).
`player::equipment` owns `Equipment` and `Spin`.
[Run progress](run-progress.md) owns `session::progress::Inventory::items_switched_on`, a
`types::Set<types::Item>`. A player turn gives movement and appearance one `Equipment` value from
that set using the common suit selector and one spin choice. Room loading uses the suit
selector at its load opportunity. A checkpoint carries the inventory used for these choices.

**Consumers.** [Movement](samus-movement.md#howsheisdrawn) uses the selected suit and spin to choose
`player::pose::Sprite` for her action and facing. Content looks up pose art and clips by the
selected figure. [Appearance](samus-appearance.md#91-content-state-and-sounds) chooses which cue
to offer for a wall-jump branch, spin start or hurt spin restart. Its ordinary palette reset
and hurt pulse receive their own observations of `types::suit::Suit`.
The [room loader](world-room-loader.md#roomloadcolours) selects a `render::SeenColours` row for
the chosen suit. [Arrival](screens-arrival.md) receives the selected row in
`scenes::arrival::ArrivalScene::suit`. Content supplies the palette rows.

**Ownership.** Movement uses the selected suit and spin to choose a sprite. Varia and
Gravity share the front-facing art. Movement still reads the individual items for abilities
such as Space Jump. Appearance owns the sound and palette rules. Health owns damage.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Items switched on | `types::Set<types::Item>`, one membership per item | `EquippedSuitAndSpin` |
| Her suit | `types::suit::Suit`, one of `Power`, `Varia`, `Gravity` | `HowSheIsDrawn`, `RoomLoadColours`, `OrdinaryDryColours`, `HurtColours`, output |
| Her spin | `player::equipment::Spin`, one of `Plain`, `SpaceJump`, `ScrewAttack` | `HowSheIsDrawn`, `WallJumpBranch`, `SpinStarts`, `HurtColours` restart, output |
| Her equipment | `player::equipment::Equipment`, her equipped items and the suit and spin they select | `HowSheIsDrawn`, `WallJumpBranch`, `SpinStarts`, `HurtColours` restart |

## Rules

### EquippedSuitAndSpin

- summary: the items Samus has switched on give her one suit and one kind of spin.
- kind: mechanic.
- params: none.
- switch: none.
- Gravity suit switched on → `Suit::Gravity` [C-gravity-plain, C-both-suits-plain,
  R-both-pairs]
- Gravity suit switched off, Varia suit switched on → `Suit::Varia` [C-varia-plain,
  R-varia-plain, R-varia-screw]
- Both suits switched off → `Suit::Power` [C-power-plain, C-power-space, R-ceres-first-spin,
  R-opening-spin]
- Screw Attack switched on → `Spin::ScrewAttack` [C-power-screw, C-power-both, R-varia-screw,
  R-both-pairs]
- Screw Attack switched off, Space Jump switched on → `Spin::SpaceJump` [C-power-space,
  C-varia-space, C-gravity-space, C-both-suits-space]
- Both spin items switched off → `Spin::Plain` [C-power-plain, C-unrelated, R-ceres-first-spin,
  R-opening-spin, R-varia-plain]
- A player turn's reading → give both choices together. A room load's reading → give the suit.
  Other items leave both choices unchanged [C-unrelated, C-both-suits-both, R-both-pairs]
- checked: oracle (R-ceres-first-spin, R-opening-spin, R-varia-plain, R-varia-screw,
  R-both-pairs), constructed (the full suit and spin combination table and C-unrelated).
