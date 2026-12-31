# Population weapon order observations

The constructed order cases borrow the common starting state and slot
advance in W-whole-flight-2 and W-whole-frozen-shots-only. Both advance slot
zero from the same position and hold to the same resulting position and
hold. Their cannon clocks differ, 15→14 and 15→15. For a running ShotsOnly
offer use the held clock from ShotSpacing. The population sees the selected
state and pending direction after the weapon opportunity. No projectile
motion is implemented by the observer check.

C-weapon-receiver-refuses is constructed with a separately refusing
receiver. The probe checks only scheduling and retained candidates.
It does not claim a witnessed world refusal or an end-to-end rollback.
