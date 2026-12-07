---
id: TASK-310
title: The first Harkonnen mission's enemy uses no superweapon
status: To Do
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-07T15:07:00Z'
labels: []
dependencies: []
ordinal: 506000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: in the first Harkonnen mission the enemy should not use its superweapon either (as was fixed for the first Atreides one).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The enemy of the first Harkonnen mission does not fire a superweapon, by GAME.EXE's rule
- [ ] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Probe: in HKStart our Atreides palace (owner 6, script side v4 under SideAIControl, later SideAIAggressive) is powered at 57 and fires its Hawk Strike every ~3 min from t184. GAME.EXE's SideAIControl (case 0x4f22a9) turns the side's AI on (0x4283f0); SideAIAggressive (0x4f22f8) also calls 0x428700. The special-weapon pattern's start (0x43ffb0) only checks every 750 updates whether one of the side's three special weapons is ready (side record +0x89c+16*id, word +8 == 4, ids from 0x67394c+0x80); so the gate must be in the aiming after 0x43dd20 / 0x4400c4. Not yet found.
<!-- SECTION:NOTES:END -->
