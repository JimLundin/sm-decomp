# Actor slots

Mechanisms: none

These rules specify the slot mechanism owned by `actors` in `actors::slots`.

## Header

A room can hold a family of actors or effects in stable numbered slots. Each family's behaviour
supplies the capacity, placement order and turn order. The shaft's stationary bursts use
capacity 18, slots 0 through 17, highest-free placement and descending turns
(C-slot-lowest and C-slot-turn-arrivals). [EffectSlots](enemy-interactions.md#effectslots)
supplies when bursts arrive and when passes hold. [EffectClip](enemy-interactions.md#effectclip)
supplies the clip and lifetime rules. Burst turns advance independently with the same
frame inputs. The separately witnessed descending
[picture order](enemy-interactions.md#shaftpictureorder) is observable even when changing the
advance order leaves the pool unchanged.

At [RoomLoadPlacesActors](../world/world-room-loader.md#roomloadplacesactors), the room loader gives
`actors::Population` to the actor families and takes `actors::PopulationReply`. Each family
supplies its ordered placements to the store as occupants for the new room. See the
[vectors](../../../scenarios/vectors/actor-slots.toml) for invented occupants.

| Quantity | Units and type | Read by |
| --- | --- | --- |
| capacity | unsigned 8-bit count of slots, 1 through 255 inclusive and fixed when a pool is created | PlaceInASlot, SlotsTakeTurns |
| slot | unsigned 8-bit ordinal, 0 through capacity minus 1 inclusive | PlaceInASlot, SlotsTakeTurns, ShaftPictureOrder |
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
  arrival [C-slot-full, C-slot-second-arrival-full].
- checked: constructed. The shaft instance has the existing EffectSlots evidence.

### SlotsTakeTurns

- kind: mechanic.
- summary: each occupant present when a pass starts gets one turn.
- params: turn order supplied by the family.
- switch: Fixed.
- begin a pass → visit the slots occupied at its start in the family's turn order. A
  pre-pass arrival is already present when this list is taken [C-slot-highest, C-slot-lowest].
- a turn stays → keep its resulting State in the same slot [C-slot-stay-state]. The
  enemy-interactions vector R-effect-change covers a burst that changes figure in the same slot.
- a turn leaves → free its slot immediately, before considering that turn's arrivals
  [C-slot-turn-arrivals].
- a turn hands over arrivals → place them in the given order, using PlaceInASlot. They take
  their first turns on the following pass even if their slots would have come later in this
  pass [C-slot-turn-arrivals, C-slot-arrival-waits].
- hold a pass → leave the occupants and their State as they stood [C-slot-hold].
- checked: constructed. The shaft supplies no arrivals from within its burst turns.

### ReplaceRoomOccupants

- kind: mechanic.
- summary: leave the old room's occupants behind and place those supplied for the next room.
- params: the family's capacity and placement order.
- switch: Fixed.
- the room load gives a new population → clear the old occupants before placing the new
  occupants in order, following PlaceInASlot [C-slot-room-replace].
- the new population's first eligible turn → visit its occupied slots by SlotsTakeTurns
  [C-slot-room-replace]. The frame schedule defines when the population acts. The family
  defines its eligible occupants and order.
- checked: constructed.

## Ceres station actors

[Station actor turns](../boss/boss-ceres-ridley.md#22-part-6-the-stations-actors-together) use
capacity 32,
slots 0 through 31, lowest-free placement and ascending turns.

| Actor-slot rule | Ceres row |
| --- | --- |
| [ReplaceRoomOccupants](#replaceroomoccupants) | Clear the old room and place the incoming population in its supplied order, occupying slots 0 through the population count minus one. |
| [SlotsTakeTurns](#slotstaketurns) | On an advancing frame, replace a ready Ridley in occupied slot 0 in place before selecting eligible occupants. Other slots retain their occupants. The warning takes the slot's turn in ascending order. A hold makes neither the replacement nor a turn offer. |
| [SlotsTakeTurns](#slotstaketurns), arrivals from a turn | At the end of Ridley's coast, admit the wall pair together, left then right, at the dense tail when both fit. Their first turn is on the next advancing actor frame. |

Ceres admits an empty population or a dense prefix of at most 32 occupants starting at slot 0.
A population with a head admits up to 31 ordinary occupants. A headless population admits up
to 32 ordinary occupants, with the first occupying slot 0. Refuse a population with a second
head, a head following an ordinary occupant, or more than 32 occupants at the family's population
reply. Validate the proposed roster before placing its entries. Refuse invalid retained data at
decode. A valid wall-producing room has room for two walls at the time of their arrival.
Check both places before admitting either wall. A pair with fewer than two places free admits
neither wall and is outside supported Ceres play. The recorded populations and wall placement
exercise dense occupancy below capacity. Sparse occupancy and exhausted capacity have no
Ceres record coverage. Slot order supplies the turn
sequence. Each actor supplies its eligibility and effects, including
[vent participation](../boss/boss-ceres-ridley.md#mountedventparticipation) and
[colour timing](../boss/boss-ceres-ridley.md#colourstogether).

## Source references

- [src/slots.rs](../../../crates/clean/actors/src/slots.rs)
  - `PlaceInASlot` (`Family`, `Placement`, `Slots::new`, `Slots::place`)
  - `SlotsTakeTurns` (`Slot`, `TurnOrder`, `Turned`, `Slots::take_turns`)
  - `ReplaceRoomOccupants` (`Slots::replace`)
- [src/effect.rs](../../../crates/clean/actors/src/effect.rs)
  - `PlaceInASlot` (`EffectSlots::accept`)
  - `SlotsTakeTurns` (`EffectSlots::advance`)
- [src/population/placing.rs](../../../crates/clean/actors/src/population/placing.rs)
  - `ReplaceRoomOccupants` (`answer_population`)
- [src/population.rs](../../../crates/clean/actors/src/population.rs)
  - `SlotsTakeTurns` (`take_population_turn`)
