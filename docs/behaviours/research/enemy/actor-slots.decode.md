# Actor slots evidence

The first user is the [shaft's stationary bursts](../../enemy/enemy-interactions.md#effectslots).
The [enemy-interactions decode](enemy-interactions.decode.md) names the records and fields for
EffectSlots, EffectClip and ShaftPictureOrder. Hall cuts 241 and 256 witness an arriving burst
entering its first figure on the same advancing pass and slot 16 being drawn after slot 17.
Hall cut 265 witnesses slot 17 keeping its occupant while advancing from the first figure
to the second. A pass that discards the surviving burst's updated State fails this field.
Shaft cut 18 witnesses a finished burst disappearing. Shaft cut 31 witnesses an arrival
dropped by the lifetime window before drawing.

The live path is `EscapeShaft::advance_effects` in
`crates/game/src/production/played/shaft/burst.rs`, then `EffectSlots::accept` and
`EffectSlots::advance` in `crates/clean/actors/src/effect.rs`.
The same pool supplies `EffectSlots::pictures` and the retained checkpoint State.
The [shaft replay](../../../../crates/verify/src/replay/played/shaft_native/effect_pool.rs) compares
all 18 stable slots, including kind, centre and phase. Its restore witness also exercises
retained slots and pending fade. Comparison of the ordering of visible pictures belongs to
ShaftPictureOrder.

The new vectors use invented occupants to distinguish shared traversal rules that an
independent burst turn cannot distinguish. In particular a burst turn itself spawns nothing,
and the live shaft adapter supplies at most one arrival each frame. Its planted failure can
delay that arrival at hall cut 241. Ordered batches and arrivals during a pass are covered
by constructed vectors. The played entry cannot supply a second arrival.

Bank 86 at 810D through 8120 visits the native burst slots in descending order. The picture
order is also descending. The engine visits the shaft bursts in that same order.
Reversing their advance order would leave the pool unchanged because each turn uses
only its own State and the fixed pass inputs. The native runner checks live occupancy
at each visit. Invented occupants exercise arrivals during a turn.

## Ceres station actors

The [Ceres source map](../boss/boss-ceres-ridley.decode.md#part-6-the-stations-actors-together) and
§22's recorded cases give these witnessed instances. Ceres keeps its turn results and content
rules.

| Ceres row | Evidence already in the Ceres spec and vectors |
| --- | --- |
| Room replacement and initial dense slots | The clear at `chain-any-0006-E0B5` cut 1690 and placements at `chain-any-0008-E021` cut 180 and `chain-any-0005-E06B` cut 184 support S-leave-all, S-arrive-escape and S-arrive-ridley. Room 2 places its vents before its doors. |
| Ascending turn order | The indexed loop at `$A0:8FD4` and S-doors-in-turn support order by slot. The later door reads the earlier door's shake. |
| Warning replacement | The warning's AI is installed in Ridley's slot 0 at the room return (cut 1270), and the text colours load on cut 1271 (WX1 to WX6). S-warning-head constructs the handoff and S-escape-start records the warning still in slot 0 at cut 1586. The current `StationActors::take_turns` applies `warning_takes_his_place` before dispatch. |
| Flyby wall pair | S-walls-placed and S-walls-first-turn track slots 2 and 3 at cuts 1157 and 1158 of `chain-any-0006-E0B5`. The backdrop queues the pair left then right. Their first turn changes their door state from Placed to Standing. |
| Mounted vent participation | The [Ceres clock comparison](../boss/boss-ceres-ridley.decode.md#mountedventparticipation) at hall cuts 239 and 240 supports R-mounted-first-turn, R-mounted-first-outside and R-mounted-held. A turn offer alone does not advance the out-of-view vent. |
| Colours | S-walls-placed records same-turn picture colours and the separate Doors fade goal. S-colours-beacon and S-colours-glow are constructed checks of colour outputs from the overlay and warning turns. Flyby effects retain the after-movement timing in FlybyEffects. |

### Vector position schema

The gate should keep the Ceres TOML layout. Dense `actors`, `next` and `after.actors`
arrays encode consecutive slots starting at 0. Each existing `after.turns[].at`,
`after.shake.by`, `after.hit.by` and `after.started[]` value becomes the numeric slot
ordinal when a typed slot replaces the current actor position at the comparison boundary.
The numeric values and TOML keys stay the same. Door `position` is a pixel pair and
`after.doors` stays in ascending slot order with other actor families omitted.
The isolated `mounted_vent_turn` rows already encode whether a turn is offered and the
participation result. Their recorded hall slots are identified in the Ceres decode notes.

### Capacity and compatibility

The enemy data clear at [bank A0](https://patrickjohnston.org/bank/A0#8A79)
covers 0x800 bytes. The visit selection bounds the offset below 0x800 and steps
it by 0x40 at $A0:8F54 through $A0:8F63. This yields 32 stable slots. The records
establish a dense prefix and the wall pair below that capacity. Sparse occupancy and
exhaustion of the native store do not occur in the Ceres records.

`actors::population::roster::StationActors` owns ordered turns, room replacement,
warning replacement and paired wall arrivals in `crates/clean/actors/src/population/roster.rs`.
Before an advancing pass, a ready Ridley gives slot 0 to the warning. The warning keeps
his final returned pose for comparisons. It is the only active occupant of that slot.

The played checkpoint format changed with the move to actor-owned state. Older captures
are kept separately. Restoring this format reads the station's actors directly, with a
`head: Option<HeadActor>` followed by `rest: Vec<RoomActor>`. The head holds the lights,
shaft overlay, Ridley or warning. Each ordinary slot holds a door, vent or mounted vent.
The actor carries its clock wherever it moves. A head leaves room for 31 ordinary actors.
A headless roster may have 0 to 32. The reader rejects invalid tags, excess occupants,
a mounted vent without its overlay and a warning before Ridley returns the room. Tests
check canonical bytes and continuation for empty, headless and headed rosters.

An authored shaft entry always places an overlay with its anchor. Before the escape it
stands in the opening pose. A scoped seed with lights alone can supply the beacon before
the escape. An escape overlay needs the shaft's rotation state. Mounted vents need all
three together. Room admission checks those relationships again on restore.

Reject a population stream with a late or duplicate head or over 32 occupants using the
existing family Unsupported reply. A rejected stream publishes no partial placements. The
native two-wall placement evidence at 1157 has both places available. The all-or-none guard
for insufficient places is a model admission decision, with no Ceres overflow record.

Game supplies the frame start, content and the supported Ridley or warning result.
The Actors crate visits the occupants in slot order. Each `ActorTurn` contributes
to the frame's hit, progress, random number, shake, colours and arrivals. Later doors
read those values as the earlier actors left them. The frame reports the turns in order.
The supplementary population follows the station pass and holds during Ridley's flyby.

Mounted vents publish participation and contact at their own slots. Their clocks advance
with participation. The post-draw shake refresh remains at the room quake opportunity.
Game applies the ordered colour runs and sends the Doors goal to the passage fade.
The flyby effects take effect after movement. The separate pool of 18 shaft effects
admits individual arrivals and defers their first turn.

### Recorded checks

The [carried room checks](../../../../crates/verify/src/replay/played/tests/station_slots.rs)
extend the indexed windows without reseeding the room at each transition.

| Indexed case | Carried comparison |
| --- | --- |
| doors/placement-music | Check the ordered population across the load at `chain-any-0005-E06B` 184 and the vent before the door at `chain-any-0009-DFD7` 247. At `chain-any-0006-E0B5` 1690 the empty native roster corresponds to a transfer with no production actor offers. The previous roster stays private until the load commits. |
| ridley/alternate-offscreen-retreat and ridley/alternate-flyby | Check both walls in slots 2 and 3, placed at 1157 and standing after their first turn at 1158. |
| ridley/alternate-warning | Carry the room through ready Ridley at 1270 and the warning's first turn in slot 0 at 1271 on both routes. The original installs the warning at 1270, with no warning turn then. |
| enemy-interactions/shaft-actor-picture | Check each mounted vent's participation against the recorded counter and slot at 239 and 241. The held pass at 240 offers no actors. The picture case compares the clocks and sprite entries. |
