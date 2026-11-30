# Samus's dress

Mechanisms: none

Vectors are in [samus-dress.toml](../../scenarios/vectors/samus-dress.toml).

## Header

[Run progress](run-progress.md) owns the items Samus has switched on. `HerDress` reads that
`Set<Item>` at each use. It gives her equipment's suit and spin, independently of her pose,
her surroundings and which content pack supplies her sprites, palettes and sounds. `Dress` has
no saved state. Switching off an item removes it from the very next reading of `HerDress`.

The shared derivation replaces the local spin selection in `samus_appearance::Spin::of`.
[Appearance](samus-appearance.md) takes its spin at a wall jump's clip branch and at the start
of a spin. The existing hurt pulse's spin restart reads the same choice. Appearance owns which
branch or request those opportunities produce. Its palette and hurt pulse accept the shared
`Suit` type and keep their supplied observations. Movement owns which sprite her pose displays.
Room loading owns which palette it loads. Health owns its suit-dependent rules and admission.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Items switched on | `Set<Item>`, one membership per item | `HerDress` |
| Her suit | `Suit`, one of `Power`, `Varia`, `Gravity` | `OrdinaryDryColours`, `HurtColours`, output |
| Her spin | `Spin`, one of `Plain`, `SpaceJump`, `ScrewAttack` | `WallJumpBranch`, `SpinStarts`, `HurtColours`, output |
| Her dress | `Dress`, the pair of her suit and her spin | output |

## Rules

### HerDress

- summary: the items Samus has switched on give her one suit and one kind of spin.
- kind: mechanic.
- params: none.
- switch: none.
- Gravity suit switched on → `Suit::Gravity` [C-gravity-plain, C-both-suits-plain,
  R-both-pairs]
- Gravity suit switched off, varia suit switched on → `Suit::Varia` [C-varia-plain,
  R-varia-plain, R-varia-screw]
- Both suits switched off → `Suit::Power` [C-power-plain, C-power-space, R-opening-spin]
- Screw attack switched on → `Spin::ScrewAttack` [C-power-screw, C-power-both, R-varia-screw,
  R-both-pairs]
- Screw attack switched off, space jump switched on → `Spin::SpaceJump` [C-power-space,
  C-varia-space, C-gravity-space, C-both-suits-space]
- Both spin items switched off → `Spin::Plain` [C-power-plain, C-unrelated, R-opening-spin,
  R-varia-plain]
- Every reading → return the suit and spin together. Other items leave both choices unchanged
  [C-unrelated, C-both-suits-both, R-both-pairs]
- checked: oracle (R-opening-spin, R-varia-plain, R-varia-screw, R-both-pairs); constructed
  (the full suit and spin combination table and C-unrelated).
