---
id: TASK-198
title: Projectile trajectories as the original
status: Done
assignee: []
created_date: '2026-11-24T18:55:00Z'
updated_date: '2026-12-28T13:55:00Z'
labels: []
dependencies: []
ordinal: 393000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Check every projectile's flight path against GAME.EXE and the rules
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every projectile kind flies the original's path (straight, arcing, homing) with its rules' figures
- [x] #2 Tests cover each kind of path
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Started. Rules: homing missiles (HEAT_B, Rocket_B, DevRocket_B…) Speed 28 TurnRate 0.3 match ours; ADP HomingDelay 5/10 to check. Trajectory=true shells (MORTAR_B, InkVine_B, KOBRAHOWITZER_B, Gas_B, Leech_B, EITSBomb_B Speed 8, IX/GUPlasma_B) carry no Speed: the original arcs them under [General] BulletGravity = 1.0; our SHELL_SPEED/SHELL_ARC/BOMBARD_* are our own. Speed = -1 bullets strike at once, as ours do. Rules keys are an indexed table of 0xc8-byte names (Trajectory at file 0x2139a4, BulletGravity at 0x211294); next: find the parser's case for those indices, the fields, and the flight code reading them.

2026-12-28: straight, lobbed (BulletGravity) and homing (HomingDelay, TurnRate) paths are done and described in docs/game-exe.md, How a bullet flies; to check off once their tests are confirmed.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Straight, lobbed (BulletGravity) and homing (HomingDelay, TurnRate) paths fly by the rules' figures as GAME.EXE has them; docs/game-exe.md, How a bullet flies. Tests cover each and pass.
<!-- SECTION:FINAL_SUMMARY:END -->
