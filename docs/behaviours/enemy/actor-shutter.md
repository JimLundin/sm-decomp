# Shutter fixture

[Example vectors](../../../scenarios/vectors/actor-shutter.toml)

Mechanisms: actors::slots

This constructed fixture exercises the population boundary. A room opts in through
a modeled entry in its ordered population. Existing rooms contain no Shutter.
Unmodeled entries retain their existing admission behavior.

## Header

Owner: `actors`. Placement extends `actors::ActorFamily` and uses
`actors::PopulationEntry`. The turn contributes `types::Hitbox` and defers
`sound::sender::Offer` with `sound::audio::CueId::Door`,
`CueAllowance::One` and `OfferPermission::Enabled`. The selected population
owner combines this family's geometry and offers through common channels.

### ShutterPlacement

- kind: mechanic.
- summary: Place a closed Shutter at room admission.
- switch: Fixed.
- checked: constructed.
- arms:
  - The Shutter row uses [PlaceInASlot](actor-slots.md#placeinaslot) and
    [SlotsTakeTurns](actor-slots.md#slotstaketurns) with one slot of its own,
    lowest-free placement and ascending visits. A second Shutter entry refuses
    admission. The station roster keeps its order and capacity. The Shutter
    turns after the station roster. [C-shutter-admitted,
    C-shutter-capacity]
  - [ReplaceRoomOccupants](actor-slots.md#replaceroomoccupants) installs the
    new entry or clears the slot. A placed Shutter starts closed with blocking
    radius eight pixels on both axes. Placement emits no sound and takes no
    random draw. [C-shutter-admitted, C-shutter-replaces-room]

### ShutterOpens

- kind: mechanic.
- summary: The first ordinary turn opens the Shutter.
- switch: Fixed.
- checked: constructed.
- arms:
  - `BeforePlayer` with ordinary presence and a closed Shutter returns the
    starting blocking box, proposes open state and defers one Door click.
    Availability of player contact geometry does not alter the offer.
    [C-shutter-held-then-opens, C-shutter-contact-withheld]
  - An open Shutter yields no box or sound. Held population and passage
    opportunities keep the slot state and yield no sound. A hold retains the
    closed box. Passage opportunities contribute no box.
    [C-shutter-held-then-opens, C-shutter-passage-held]

### ShutterRollback

- kind: mechanic.
- summary: The turn candidate and sound commit together.
- switch: Fixed.
- checked: constructed.
- arms:
  - A refused selected turn discards the would-open candidate and its deferred
    click. Restoring the pre-turn checkpoint keeps the closed Shutter.
    [C-shutter-refusal-and-restore]
  - A successful retry opens and queues one click. Restoring the post-turn
    checkpoint retains open state. The following ordinary turn is unblocked and
    requests no second click. [C-shutter-refusal-and-restore]

## Source references

- [src/population/placing.rs](../../../crates/clean/actors/src/population/placing.rs)
  - `ShutterPlacement` (`answer_population`)
- [src/population.rs](../../../crates/clean/actors/src/population.rs)
  - `ShutterOpens` (`take_population_turn`)
