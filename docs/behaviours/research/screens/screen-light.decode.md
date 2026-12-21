# The screen's light: decode and harness

Companion to the [screen-light spec](../../screens/screen-light.md). Keep these notes outside
confined exports.

## Sources

### LightFades

The rule is the arithmetic of the fade routines below, read through each screen's records first and
pinned in the bank logs by each screen's decode notes, which hold every row's sources:

- `$8B:9100..911A` (fast fade in: brightness plus the step, at 0Fh or above 0Fh and done) and
  `$8B:90B8..90D4` (fast fade out: brightness less the step, at 0 or below 80h and done): rows
  `logo_brightens`, `logo_dims`, `skip_dims` and `title_brightens`
  ([power-on](screens-boot.decode.md#logobrightens-logoheld-logodims),
  [title](screens-title.decode.md#shared-with-the-power-on-spec)).
- `$8B:90D5` (slow fade out, one level a step, its 8-bit count stepping at 1 or 0; at level 0
  it returns done, the light kept): `title_leaves` and the intro's `SLOW_DARKENS`
  ([intro](screens-intro.decode.md)); `$8B:911B` (slow fade in, the same count):
  `SLOW_BRIGHTENS`.
- `$80:8924..894C` (handle fading out: the counter less one while it stays at 0 or above, else
  the counter back to the delay and the level down one; at level 1 forced blank at level 0, at
  level 0 the brightness kept): `menu_dims`, `picture_darkens`, `SCENE_BLACKS_OUT`,
  `PLATFORM_DIMS`, and with delay 0 the options' `DARKENS`
  ([file select](screens-file-select.decode.md), [flight](screens-flight.decode.md),
  [explosion](screens-explosion.decode.md), [blackout](screens-blackout.decode.md)).
- `$80:894D` (handle fading in: the counter less one unless negative, else the counter back to
  the delay and `(0051 + 1) & 0Fh`, stored unless 0, so level 15 stays, blank included):
  `menu_brightens`, `picture_brightens`, `GUNSHIP_APPEARS`, `STATION_BRIGHTENS`, and with
  delay 0 the options' `BRIGHTENS` ([arrival](screens-arrival.decode.md),
  [zebes](screens-zebes.decode.md), [options](screens-options.decode.md): `$82:EF18`, `$82:EFDB`,
  `$82:EE92`).

For `$80:8924` and `$80:894D` the restart is the delay `$0723` and the count the counter
`$0725`; they step when the decremented counter goes negative (`AtZero`). For `$8B:90D5` and
`$8B:911B` the roles swap: the count is `$0723`, held in 8 bits (`SEP #$30; DEC $0723`), and the
restart `$0725` (`LDA $0725; STA $0723`); they step when the decremented count is 0 or negative
(`AtOne`). An 8-bit count of 129 to 255 there steps at once, and a count above 255 cannot be
held: the shared rule's `FadeCount` differs only in states the game never reaches.
The callers set the counter to the restart as they start a fade (`begins`), as each screen's
notes record.

## RAM mapping

| Quantity | Source | Notes |
| --- | --- | --- |
| screen | the brightness mirror `$7E:0051`, or the record's `inidisp` (`$2100`) at the cut | bit 7 forced blank (`Blank`), the low nibble the level |
| fade's count | `$7E:0725` under `$80:8924`/`$80:894D`; `$7E:0723` (8-bit) under `$8B:90D5`/`$8B:911B` | each screen's notes say when it is meaningful |
| restart | `$7E:0723` under `$80:8924`/`$80:894D`; `$7E:0725` under `$8B:90D5`/`$8B:911B` | a rule here: each row's restart |

## Harness

The rule has no harness of its own. It is compared through each screen's vectors and replay
fields, as each screen's notes state; no field or mask is added here.
