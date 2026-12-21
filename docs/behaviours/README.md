# Find a behaviour

Choose what happens on screen or in play. Each folder groups rules by subject.
The filename without its extension identifies the model. Within the file,
look for the entry heading, the conditions that lead to each result and the
`checked` line. Search the linked vectors for an example ID to see the inputs
and the expected result.

| Area | Start here |
| --- | --- |
| [Audio](audio/) | [Music requests](audio/audio-music-request.md), [sound offers](audio/audio-sender.md) and [delivery and replies](audio/audio-transport.md) |
| [Game](game/) | [Which scene plays](game/modes.md), [room work](game/room-work.md), [time](game/play-time.md), [random draws](game/shared-random.md) and [sprite order](game/sprite-draw-list.md) |
| [Samus](samus/) | [Movement](samus/samus-movement.md), [appearance](samus/samus-appearance.md), [equipment](samus/samus-equipment.md) and [health](samus/samus-health.md) |
| [Weapons](weapons/) | [Power beam and cinematic missiles](weapons/weapons-projectiles.md) |
| [World](world/) | [Room loading](world/world-room-loader.md), [blocks](world/world-blocks.md), [camera](world/world-camera.md) and [doors](world/world-doors.md) |
| [Enemies](enemy/) | [Actor slots](enemy/actor-slots.md), [contact](enemy/contact.md) and [actor pictures](enemy/enemy-interactions.md) |
| [Bosses](boss/) | [Ridley, the Ceres doors and the escape](boss/boss-ceres-ridley.md) |
| [Interface](interface/) | [Status bar, mini-map and countdown](interface/interface-hud.md) |
| [Run](run/) | [Inventory and progress](run/run-progress.md) and [save files](run/save-files.md) |
| [Screens](screens/) | [Boot](screens/screens-boot.md), [title](screens/screens-title.md), [intro](screens/screens-intro.md), [arrival](screens/screens-arrival.md) and [shared fades](screens/screen-light.md) |

## Why a landing can be silent

Start with [RoomSoundWork](game/shot-audio-order.md#roomsoundwork) for the order
of offers. Follow [EffectJoins](audio/audio-sender.md#effectjoins) for the queue
decision. In the [room sound vectors](../../scenarios/vectors/shot-audio-order.toml),
compare `C-door-takes-place` and `C-door-silent`. Both start with five footsteps
waiting. In the first, the door takes the sixth place and the landing gets
`AtLimit`. In the second, the landing joins.

These examples end at the queue. [RequestDelivery](audio/audio-transport.md#requestdelivery)
needs a service opportunity and a reply. See
[what room work proves](game/shot-audio-order.md#what-the-examples-prove)
before drawing conclusions about playback.
