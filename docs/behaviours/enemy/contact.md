# Box contact

Mechanisms: none

C1, contact. Covers shared box contact rules and ordinary power shots at Ceres doors.
Vectors: [contact.toml](../../../scenarios/vectors/contact.toml).

## Ceres-door beam contact

This piece decides which ordinary power shot a single Ceres door spends. It reads W1's current
shot bodies after their movement and appearance update, and B8's current door contact state.
It reports a stable `ShotSlot` to W1's `EndingShot`; it never moves a shot or changes a door.
The actor framework owns selection, invincibility countdown and other contact kinds.
[B8](../boss/boss-ceres-ridley.md) owns door animation, solidity, sounds and shakes. For the Ceres
station’s actors, [the population schedule](../game/population-schedule.md#runningpopulation)
admits the pass and
[the station](../boss/boss-ceres-ridley.md#22-part-6-the-stations-actors-together)
orders the turns.

The caller supplies a door when that actor is due for contact, with its properties as they stand
then, including effects of earlier actors. A retained beginning-of-frame processing membership
is distinct from the solid interaction membership Samus's movement reads. Neither membership
freezes actor properties. Contact takes place after the shots move, before this door changes its
own phase. The caller applies each returned consumption immediately; later actors read the
resulting current shot bodies. No expected future output is an input.

Supported actors are B8's ordinary left/right Ceres doors and shaft door, with a single box.
The domain is total over the quantities below. Other species, multiple contact boxes, missiles,
bombs, other beam families, incoming shots, Samus touch/damage and actor selection rules
are neighboring capabilities, not silently mapped to this contract. A producer that cannot
establish the supported contract reports an unsupported capability at its edge.

## Quantities

Beam contact retains no State. Each call reads the following independently meaningful quantities.
Positions and radii are whole pixels, unsigned 16-bit words; fractions do not affect overlap.

| Quantity | Domain type and meaning | Read by |
| --- | --- | --- |
| actor updates | `ActorUpdates`, `Enabled` when the frame processes actors, `Disabled` otherwise | ContactAllowed |
| interactions | `Interactions`, `Enabled` when contact is allowed globally, `Disabled` otherwise | ContactAllowed |
| Samus time | `ContactTime`, `Running` or `Stopped` for Samus | ContactAllowed |
| enemies time | `ContactTime`, `Running` or `Stopped` for enemies | ContactAllowed |
| processing membership | `ProcessingMembership`, `Present` for actors in the current processing receipt, `Absent` otherwise | ContactAllowed |
| protection remaining | `ProtectionFrames`, unsigned 16-bit count of frames as they stood at the start of this contact opportunity | ContactAllowed |
| door contact | `DoorContact`: Passable, WithoutFigure or Box with centre and radii; visibility alone does not make a door passable | ContactAllowed, BoxOverlap |
| shot count | `ShotCount`, unsigned 16-bit number of owned shots | ContactAllowed |
| shots | W1's five stable `ShotSlot` values, each Free, Impact or Power. Power gives its centre, radii and `ShotConsumption` (`Available` or `Consumed`) | FirstPowerShot |
| consumption | optional `ShotSlot`, the shot this door spends | W1 EndingShot; output |

Vectors and scoped replay inputs store each condition by case name. The framework supplies
the individual conditions, and the model combines them. The framework owns the protection
countdown and supplies the remaining frames at the start of this opportunity. An initial value
of one suppresses this contact even if the caller reduces it to zero later.
`WithoutFigure` indicates that the door lacks a contact figure. A hidden tangible shaft wall
with a contact figure remains a Box.

## Behaviours

### ContactAllowed
- kind: mechanic.
- summary: a passable door or a paused interaction cannot spend a beam.
- params: none.
- switch: Fixed.
- actor updates disabled, interactions not enabled, either stopped-time condition, absent processing
  membership, or protection remaining positive → no consumption [C-disabled-actors,
  C-disabled-interactions, C-Samus-stopped, C-enemies-stopped, C-not-processing, C-protected-one,
  C-protected-two].
- door Passable or WithoutFigure, or shot count zero → no consumption [C-passable, C-no-figure,
  C-count-zero].
- actor updates and interactions enabled, neither stopped-time condition, present processing
  membership, zero protection, door Box and shot count nonzero → resolve its overlap with the power
  shots [C-inside, C-edge].
- checked: constructed (C-inside, C-passable, C-disabled-actors, C-disabled-interactions,
  C-Samus-stopped, C-enemies-stopped, C-not-processing, C-protected-one, C-protected-two,
  C-no-figure, C-count-zero, C-edge).

### BoxOverlap
- kind: quirk.
- summary: a beam must cross the edge of the door's box; touching an edge is insufficient.
- params: none.
- switch: Fixed.
- Apply [`RadiiOverlap`](#radiioverlap) to the shot and door boxes → the shot overlaps when
  both axes pass [C-inside, C-edge, C-y-edge, C-negative, C-wrap, C-half-world, C-zero-radius].
- checked: constructed (C-inside, C-edge, C-y-edge, C-negative, C-wrap, C-half-world,
  C-zero-radius).

### FirstPowerShot
- kind: mechanic.
- summary: each door spends the first overlapping power shot, with no special reaction from the
  door.
- params: none.
- switch: Fixed.
- contact allowed → consider stable ShotSlot values in ascending order, ignoring Free and Impact;
  return the first overlapping Power, including a Power already consumed [C-first,
  C-skip-free-impact, C-already-consumed].
- no overlapping Power → no consumption [C-miss].
- a shot returned → the door is unchanged; no damage, animation, sound, shake or other shot response
  is emitted [C-inside, C-first].
- caller applies consumption → retain the shot body this frame; a later door may report that same
  slot again; W1 removes it on its next update [C-two-doors].
- checked: constructed (C-inside, C-first, C-skip-free-impact, C-already-consumed, C-miss,
  C-two-doors).

## RadiiOverlap

For each axis, take the difference of the whole-pixel centres modulo 65,536, interpret it as
signed 16-bit, and take its unsigned magnitude. A difference of −32,768 has magnitude 32,768.
The axis overlaps when that magnitude is strictly less than the full sum of the two unsigned
16-bit radii. Both axes must overlap.

The door's `BoxOverlap` and Ridley's [`TailHits`](../boss/boss-ceres-ridley.md#tailhits) use this
rule.

## WrappedRadiiOverlap

Use the same centre gap as [`RadiiOverlap`](#radiioverlap). For each axis the gap must be
strictly less than the sum of the radii reduced modulo 65,536. Both axes must overlap.

Samus's [`SolidEnemies`](../samus/samus-movement.md#solidenemies) uses this rule for her reach.

## EdgesTouch

On each axis, the body's lower and upper edges are its centre minus and plus its radius,
respectively, modulo 65,536. Take each edge difference modulo 65,536 and interpret it as
signed 16-bit. The reach's left edge minus the body's upper x edge and the reach's top edge
minus the body's upper y edge must be negative. The reach's right edge minus the body's
lower x edge and the reach's bottom edge minus the body's lower y edge must be zero or positive.

The steam vent's [`PuffTouches`](../boss/boss-ceres-ridley.md#pufftouches) uses this rule.

## Source references

- [src/lib.rs](../../../crates/clean/collision/src/lib.rs)
  - `BoxOverlap` (`has_door_overlap`)
  - `ContactAllowed` (`ContactConditions`, `ContactConditions::allowed_box`, `DoorContact`,
    `ProtectionFrames`, `ShotCount`, `consumption`)
  - `FirstPowerShot` (`ContactShot`, `consumption`)
- [src/overlap.rs](../../../crates/clean/collision/src/overlap.rs)
  - `RadiiOverlap` (`has_radii_overlap`), `WrappedRadiiOverlap` (`is_wrapped_overlap`),
    `EdgesTouch` (`has_edge_contact`)
- [projectiles/src/domain.rs](../../../crates/clean/projectiles/src/domain.rs)
  - `FirstPowerShot` (`ShotState::contact_shot`, `State::contact_door`)
