# Evidence and retained differences

This area is outside both confined roles. Start with the [behaviour index](../README.md).
Use the same area and file stem here. A file ending in .decode.md holds sources, attribution,
measurements and comparison details. A file ending in .gaps.md records retained differences,
the evidence still missing and who owns it. The [escape survey](boss/ceres-escape.survey.md)
and [clock sources](game/play-time-ceres.sources.toml) are research inputs too.

## Trace a room sound

1. [RoomSoundWork](../game/shot-audio-order.md#roomsoundwork) owns order. Check its
   [permission evidence](game/shot-audio-order.decode.md#room-sound-permission)
   beside the [room vectors](../../../scenarios/vectors/shot-audio-order.toml).
2. Follow the offer to [EffectJoins](../audio/audio-sender.md#effectjoins).
   The [sender gaps](audio/audio-sender.gaps.md) separate producers with a live queue
   from those observed only at the offer. See the [sender evidence](audio/audio-sender.decode.md).
3. A [music change](../audio/audio-music-request.md#changesholdtheeffects) can hold
   service. Consult the [music witnesses](audio/audio-music-request.decode.md#harness-contract)
   and [start and service gaps](audio/audio-music-request.gaps.md).
4. Check [delivery](../audio/audio-transport.md#requestdelivery) against the
   [transport comparison](audio/audio-transport.decode.md#harness-note) and
   [native and played limits](audio/audio-transport.gaps.md#native-and-played-inputs).
   Find *audio/native-control* and *audio-sender/missing-service-inputs* in the
   [replay index](../../../scenarios/replay/index.toml) and
   [baseline](../../../scenarios/replay/baseline.toml).
   The latter checks a refusal when independent inputs are missing.
