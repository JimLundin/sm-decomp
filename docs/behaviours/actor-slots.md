# Actor slots

Mechanisms: none

These rules specify the planned `types::slots` mechanism.

## Header

A room can hold a family of actors or effects in stable numbered slots. Each family's behaviour
supplies the capacity, placement order and turn order. The first family is the shaft's
stationary bursts. [Enemy interactions](enemy-interactions.md#effectslots) supplies the
bursts' 18 slots, highest-free placement, clip and lifetime rules, and descending picture
order. The burst turns advance in descending slot order. Each uses only its own state and the
same frame inputs, so the advance order has no separate visible witness in this family.

This contract takes over the placement and lifetime traversal of the burst pool. The burst's
phase, figure and origin still belong to enemy interactions. The shaft supplies arrivals
before advancing the pool. See the [vectors](../../scenarios/vectors/actor-slots.toml) for
invented occupants.

| Quantity | Units and type | Read by |
| --- | --- | --- |
| capacity | count of slots, fixed when a pool is created | PlaceInASlot, SlotsTakeTurns |
| slot | zero-based ordinal in the pool | PlaceInASlot, SlotsTakeTurns, ShaftPictureOrder |
| occupancy | each slot empty or holding one occupant with family State | PlaceInASlot, SlotsTakeTurns |
| placement order | lowest free or highest free, as selected by the family | PlaceInASlot |
| turn order | ascending or descending slot ordinal, as selected by the family | SlotsTakeTurns |
| turn result | stay or leave, plus an ordered list of new occupants | SlotsTakeTurns |

### PlaceInASlot

- kind: mechanic.
- summary: a new occupant takes the family's preferred free slot.
- params: capacity and placement order supplied by the family.
- switch: Fixed.
- create a pool → all slots start empty [C-slot-empty].
- an arrival with one or more empty slots → occupy the lowest or highest free slot according
  to the family's placement order. Multiple arrivals are considered in the order supplied
  [C-slot-highest, C-slot-lowest].
- an arrival when full → discard it. A slot released later does not recover the discarded
  arrival [C-slot-full].
- checked: constructed. The shaft instance has the existing EffectSlots evidence.

### SlotsTakeTurns

- kind: mechanic.
- summary: each occupant present when a pass starts gets one turn.
- params: turn order supplied by the family.
- switch: Fixed.
- begin a pass → visit the slots occupied at its start in the family's turn order. A
  pre-pass arrival is already present when this list is taken [C-slot-highest, C-slot-lowest].
- a turn stays → keep its resulting State in the same slot [C-slot-stay-state]. The shaft's
  R-effect-change exercises this rule when the burst changes figure but keeps its slot.
- a turn leaves → free its slot immediately, before considering that turn's arrivals
  [C-slot-turn-arrivals].
- a turn hands over arrivals → place them in the given order, using PlaceInASlot. They take
  their first turns on the following pass even if their slots would have come later in this
  pass [C-slot-turn-arrivals, C-slot-arrival-waits].
- hold a pass → leave the occupants and their State as they stood [C-slot-hold].
- checked: constructed. The shaft supplies no arrivals from within its burst turns.
