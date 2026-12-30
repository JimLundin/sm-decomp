# Samus resumes her spin sound

## Header

Area crate: `player`.

Mechanisms: none

Mechanism spec: [sound effect offers](../audio/audio-sender.md#the-senders-rows).

The passage asks [Appearance](samus-appearance.md) for Samus's sound when
[the brightening work releases sound](../world/world-doors.md#thefades). This entry selects
the cue for that request. The [vectors](../../../scenarios/vectors/samus-passage-spin.toml)
use invented figures and clip progress.

**Reads.** The passage's `rooms::doors::SamusSound::SpinAgain` requests an Appearance
opportunity. The frame passes the current `player::appearance::Figure` and
`player::appearance::ClipProgress` from [her figure and clip](samus-appearance.md#12-her-pose).
Use the figure retained for her pose and the current clip position even when passage
work holds the animation. A progress position names a step, including a step whose hold
has reached zero. For a wall jump, the clip's `player::appearance::Branch` gives
the Space Jump and Screw Attack section starts.

**Gives.** An optional `sound::EffectOffer` with occasion `PassageSpinRestart`.
[Sound](../audio/audio-sender.md#effectjoins) owns the queue and permission. The passage and
[room sound work](../game/shot-audio-order.md#roomsoundwork) own when the actor turns and the
doorway's permission changes. Appearance's [hurt recovery](samus-appearance.md#hurtcolours)
continues to give its own `HurtSpinRestart` occasion.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| current figure | `player::appearance::Figure`, the selected pose's action and sprite | `PassageSpinRestart` |
| current clip position | `player::appearance::ClipProgress`, steps from zero in the held clip | `PassageSpinRestart` |
| wall-jump section starts | `player::appearance::Branch`, the held clip's named Space Jump and Screw Attack start steps | `PassageSpinRestart` |
| passage restart offer | optional `sound::EffectOffer`, one named cue | Sound |

### PassageSpinRestart

- kind: output
- summary: Samus's held spin figure determines which sound resumes at passage release.
- params: the clip's wall-jump section starts.
- switch: **Parameter**, the authored clip.
- checked: oracle (passage release cuts), constructed (C-held-opportunity,
  C-standing, C-plain-figure, C-space-figure, C-screw-figure, C-wall-low,
  C-wall-space-first, C-wall-space-last, C-wall-screw-first, C-wall-screw-held,
  C-wall-authored-section, C-wall-refused-sections).

- No restart opportunity, or her action is neither spinning nor wall jumping → give no
  offer [C-held-opportunity, C-standing].
- Spinning with the Space Jump figure → offer `SpaceJump` [C-space-figure].
- Spinning with the Screw Attack figure → offer `ScrewAttack` [C-screw-figure].
- Spinning with any other figure → offer `PlainSpin` [C-plain-figure].
- Wall jumping with a readable clip and current position before the Space Jump section →
  offer `PlainSpin` [C-wall-low].
- Wall jumping from the Space Jump section's start up to the Screw Attack section's
  start → offer `SpaceJump` [C-wall-space-first, C-wall-space-last, C-wall-authored-section].
- Wall jumping from the Screw Attack section's start onward → offer `ScrewAttack`
  [C-wall-screw-first, C-wall-screw-held].
- This wall-jump opportunity lacks readable section starts in order within its clip →
  refuse the required content for this opportunity [C-wall-refused-sections].

Use the same [wall-jump branch](samus-appearance.md#walljumpbranch) that selects the
clip sections. Its three destinations name the three shown starts in order. Use the
clip's own section boundaries when a clip changes.
The current figure and clip position stay in place.
Every selected cue uses the same named restart occasion.
