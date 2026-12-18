# The connected running frame

## Header

Area crate: `session`. The room frame schedule moves to `play` with #1025.

Mechanisms: none

This entry covers the ordinary running scope with a plain figure and its optional early mini-map.
It replaces the choice of turn and the values passed between owners in
production/connected.rs's frame. Game keeps admission and atomic installation
of each owner's returned state. The scope reads Movement, Appearance and Camera's existing types
and HUD's existing mini-map input. It leaves geometry, clip rules, following, graphics, sound
permissions and consumer implementation to their owning domains.

| Quantity | Unit and domain type | Read by |
| --- | --- | --- |
| playing figure | one Appearance Figure, as the previous frame left it | Appearance, Movement |
| early position | one Movement Position, after her moves | mini-map |
| completed motion | one Movement Outcome and the resulting Samus State | Appearance, Camera |
| completed turn | one successful connected frame | frame continuation |

## Entries

### RunningFrame

- kind: mechanic
- summary: motion, the mini-map and the camera each read her at their own point in the frame.
- switch: none
- Ordinary running → Movement gets the playing figure's sprite and the Appearance cues that bear
  on her movement. Appearance uses that playing figure for the live clip and receives her
  movement events, dash, descent, vertical speed and newly selected figure. Camera follows
  with the completed Movement result
  [R-running, R-running-release, C-moving-and-turning].
- Early mini-map present → give the map her position after her moves, before any further
  displacement from aiming or fitting the new figure. Camera still follows completed Movement
  [R-map-distinct, R-map-equal, C-moving-and-turning].
- Early mini-map absent → the map has no turn [C-moving-without-map].
- checked: oracle (R-running, R-running-release, R-map-distinct, R-map-equal); constructed
  (C-moving-and-turning, C-moving-without-map).

## Order that matters

Movement precedes the consumers of its result. The mini-map's earlier reading can be handed to it
after Movement returns if the early position is preserved. Appearance and Camera can independently
consume their Movement outputs in this scope. The schedule returns Movement, the optional MiniMap,
Appearance and Camera in that order. The Appearance cues that Movement uses concern the carried
figure and clip
and grant no permission to advance the live Appearance state twice.

The connected scope always reaches its selected owners on an admitted turn. A refusal leaves
the carried state and completed turn count intact. Admission requires the ordinary running
family available in this scope. Frame completion and hardware publication are outside this entry.
