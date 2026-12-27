---
id: TASK-381
title: Find in GAME.EXE what we still guess of fire and damage
status: Done
assignee: []
created_date: '2026-12-27T09:03:00Z'
updated_date: '2026-12-27T10:01:00Z'
labels: []
dependencies: []
ordinal: 579000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Trace in GAME.EXE, and do as it does: which units fire on the move and how a body or tower turns to aim, how long a stealthy unit is seen after firing, the Eye in the Sky's bombs, how repair works, and suppression.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Which units fire on the move, and the turning to aim, go by GAME.EXE
- [x] #2 Being seen after firing goes by GAME.EXE
- [x] #3 The Eye in the Sky drops what GAME.EXE has it drop
- [x] #4 Repair vehicles and pads mend as GAME.EXE has them
- [x] #5 Suppression is done as GAME.EXE does it
- [x] #6 docs/game-exe.md says what was found and where; docs/not-implemented.md no longer lists it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Found in GAME.EXE and done as it does: guns whose model plays Fire N apart fire on the move; guns swing at their joints' rates and bodies at TurnRate, firing once nothing is left to turn; idle guns look about; pop-up turrets rise and sink as long as their models' runs; stealth goes by StealthDelay and StealthDelayAfterFiring, health, Size and UnstealthRange; an Eye in the Sky drops 10 bombs; repair vehicles mend 5 an update, their own side only, with their arms; soldiers are suppressed. Addresses in docs/game-exe.md. Not read: a stealth condition of the campaign's computer sides (0x55f076). Suite passes but for render::original::scratch_measure::measure, which failed before; the missions' losses are those known before; battles_of_the_disc_stay_in_step passes. Not looked at on the screen.
<!-- SECTION:FINAL_SUMMARY:END -->
