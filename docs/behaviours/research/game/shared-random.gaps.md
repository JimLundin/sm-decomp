# Shared random sequence gaps

Companion to the [shared random sequence](../../game/shared-random.md).

### G1. The native reset precedes its first production read

The original initializes the number during unfinished boot settling, after the startup display
wait and before the cartridge checks. On `any-power-on` the new number is visible starting
at cut 262. The scene runner first needs the initialized sequence at the boot release on
cut 271, from which it calculates the first title draw. Earlier boot cuts have no production
random observation. Predicted timing within boot settling belongs to #1049. See the
[reset and opening trace](shared-random.decode.md#power-on-reset-and-title-continuation).
