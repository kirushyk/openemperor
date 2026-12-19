---
id: TASK-193
title: Machine gun turret's rate from the rules
status: Done
assignee: []
created_date: '2026-11-24T18:51:00Z'
updated_date: '2026-12-19T12:24:00Z'
labels: []
dependencies: []
ordinal: 388000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The machine gun turret fires at the wrong rate
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Its reload is the rules' ReloadCount for its weapon
- [x] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE fires once per TurretAttach turret when it is ready (0x55210c loop over two turrets, readiness 0x5510b0), not once per joint: HKGunTurret's one turret (Base -> Gun, both HKGunTurret_B, ReloadCount 100) fires every 100 updates; ATPillboxGun's HMG_B every 25. The bullet table already had those reloads.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The wrong rate came from counting the reload down in f32 seconds: 4.0 - 100 x 0.04 leaves 2.7e-6, so the turret fired every 101 updates (and every reload of 30, 45, 76... updates took one more). Combat::fire now counts a reload as done within RELOAD_SLACK (1 ms, far below an update). New test: the gun turret and the pillbox, with their real weapons, fire exactly every 100 and 25 updates.
<!-- SECTION:FINAL_SUMMARY:END -->
