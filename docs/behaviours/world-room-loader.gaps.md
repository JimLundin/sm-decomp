# The room loader's gaps

Companion to [the room loader](world-room-loader.md). Each row is a rule the spec could not
establish from the records held, and what would settle it. The spec's Open questions list them.

| Gap | What the spec says | What settles it |
| --- | --- | --- |
| A start's version read by its entrance | `RoomLoadChoosesVersion` asks run-progress with the start's entrance. Game asks with no entrance today. No recorded start loads a room whose versions read the entrance, so the two agree on every record. | A start into a room with an entrance condition, or the original's start path read for which entrance the version choice sees (decode notes). |
| The contents turn's finer order | `RoomLoadOrder` states only the setup before the actors, and the actors' own order. The letting go, the colours, the music and the background have no recorded cut between them. | A record with a cut inside the contents turn of a room that has projectiles, colour effects or music to change; the decode notes name the original's order for the integrator. |
| The start's brightening | `StartLoad` says a start comes up as the passage's brightening does. This rests on the original alone. | The arrival rows (`any-ceres-arrival`, `any-zebes-arrival`): the colours at each frame after the start, against world-doors' `Fading` at `d` = 12. |
| The new game's preface | The new game's start and the Landing Site's run one start path; world-landing-load states the Landing Site's preface only. | The `any-ceres-arrival` row's preface cuts against world-landing-load's entries, with Ceres's destination. |
| The room's music | `RoomLoadAsksMusic` asks the version's track. The room content holds no track and `sound` has no request type for one. | AF1's music field and a `sound` request type; U1 for when it plays. |
| The room's effects | The haze, the quakes and the liquids start with the room. No effects type receives a room's effects, and game starts them itself. | A receiving type in `effects`, added by the round that moves the effects' start. |
| Placements and screens on two turns | Screens take their kinds at the build turn, placements their places at the contents turn. Game places both at the build turn; Ceres's rooms place no block, so no record tells them apart. | A recorded passage into a room with a scroll or stand-in placement, compared at the cuts between the build and the contents turns. |
| Elevators and the door into another area | Later rows of `Passage`. | R1's later pieces. |
| The time a load takes | The platform's progress reports and the passage's turns are borrowed timing. | T1. |
