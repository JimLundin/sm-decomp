# Discovery's sound choices

## Header

Area crate: `scenes`.

Mechanisms: none

Mechanism spec: [sound effect offers](../audio/audio-sender.md#the-senders-rows).

[Discovery](screens-discovery.md) supplies its own shell and baby sound choices.
The scene's `HatchSound` and `CrySound` are one `sound::EffectOffer` each. The
encounter gives an ordered list of those offers at its own
[room opportunities](screens-discovery.md#discoveryroomturn).
The frame passes that list to Sound. Sound uses its cue and occasion rows.
[Invented vectors](../../../scenarios/vectors/screens-discovery-sound.toml).

### DiscoverySoundChoices

- kind: output
- summary: the breaking shell and the baby's cries use the sounds selected with the encounter.
- params: the scene's two sound choices.
- switch: **Parameter**, authored sound choices.
- checked: constructed (C-hatch-default, C-hatch-changed, C-hatch-waits, C-cry-changed).

- [ShellScatters](screens-discovery.md#shellscatters) reaches its marker → offer
  the scene's hatch cue [C-hatch-default, C-hatch-changed].
- The cut stops before that work runs → no hatch offer on this cut [C-hatch-waits].
- [SlimeFalls](screens-discovery.md#slimefalls) or
  [BabyFollows](screens-discovery.md#babyfollows) calls for a cry → offer the scene's
  cry cue as it gives it [C-cry-changed]. Shell and cry keep their order from the
  [encounter](screens-discovery.md#encounter-rules).

Change the hatch cue without changing the encounter's timing, picture or cry cue.
`C-hatch-changed` gives the same encounter work as `C-hatch-default` and compares
the producer's offer and the different queue it reaches. The test's starting
encounter is the same in both cases.
