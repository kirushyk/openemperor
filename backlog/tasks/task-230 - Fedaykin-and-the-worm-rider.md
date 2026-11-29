---
id: TASK-230
title: Fedaykin and the worm rider
status: Done
assignee: []
created_date: '2026-11-29T18:30:00Z'
updated_date: '2026-11-29T21:10:00Z'
labels: []
dependencies: []
ordinal: 426000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
FRADVFremen and WormRider: upgraded Fremen camp; the thumper on sand calls a worm that the Fedaykin rides
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The upgraded Fremen camp makes Fedaykin
- [x] #2 Deployed on sand it calls a worm it rides as a WormRider for WormRiderLifespan, as GAME.EXE has it
- [x] #3 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Fedaykin made at the upgraded Fremen camp with SoundInf_B (sonic wave), 15 s (589 against a warrior's 432). Thumper and worm rider still to do.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::WormRider (WormRider: 10000, None, speed 6, turn 0.05, view 24, Size 3) goes Going::Burrowing, sand only. The Fedaykin deploys only on sand (SpecialGround) with his gun held; his thumper waits MinWormRideWaitDelay + up to MaxWormRideWaitDelay (thumping_seconds), shows WormSign0 100 updates before (Worms::sign), then he becomes the rider in place (become_role), as 0x5662a9 swaps him for his Resource. The rider bites with Worm_b (1000, HEAT_W, 100, 2.5 tiles), wanders to random sand when idle, and after WormRiderLifespan 1000 is a Fedaykin again (0x5720ba).
<!-- SECTION:FINAL_SUMMARY:END -->
