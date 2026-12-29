---
id: TASK-310
title: The first Harkonnen mission's enemy uses no superweapon
status: Done
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-29T13:01:00Z'
labels: []
dependencies: []
ordinal: 506000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: in the first Harkonnen mission the enemy should not use its superweapon either (as was fixed for the first Atreides one). GAME.EXE has no such rule; the user chose to hold computer sides to the mission's tech level.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The enemy of the first Harkonnen mission does not fire a superweapon (the user's choice; GAME.EXE has no such rule)
- [x] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Probe: in HKStart our Atreides palace (owner 6, script side v4 under SideAIControl, later SideAIAggressive) is powered at 57 and fires its Hawk Strike every ~3 min from t184. GAME.EXE's SideAIControl (case 0x4f22a9) turns the side's AI on (0x4283f0); SideAIAggressive (0x4f22f8) also calls 0x428700. The special-weapon pattern's start (0x43ffb0) only checks every 750 updates whether one of the side's three special weapons is ready (side record +0x89c+16*id, word +8 == 4, ids from 0x67394c+0x80); so the gate must be in the aiming after 0x43dd20 / 0x4400c4. Not yet found.

Traced further (TASK-340): the special-weapon pattern is added to every AI side (0x43eca0, type 2) and runs while the side is not human (0x44c830 -> side+0x48). The +0x3d3 availability flag is DisableIfNoSpiceOnMap, not a superweapon switch. The superweapon kinds have no TechLevel (default 0, 0x5257e6). It charges at power figure >= 50, in BuildTime x the side's build-time share. HKStart's v4 camp makes 300 and uses 260, so its figure is 56.7. Its target is the megatile of most known AIThreat; it knows everything after TicksUntilAISeesIntoShroud = 3000 updates (2 min). So GAME.EXE has no rule that keeps HKStart's Hawk Strike from firing once charged (~3 min) at the player's troopers or assault tanks. Holding it back would go against GAME.EXE; this needs the user's decision.

The user decided: a computer side is held to the mission's tech level here too, a chosen difference from GAME.EXE: its superweapon does not charge until the battle's tech level has brought its palace (TechLevel 8).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
In a campaign's battle a computer side's superweapon does not charge until the battle's tech level has brought its palace (8). A chosen difference from GAME.EXE, which has any palace on the map charge. The player's, a captured palace's too, is as before. Covered by the_computers_superweapon_waits_for_the_tech_level_of_its_palace; missions and the in-step test as before.
<!-- SECTION:FINAL_SUMMARY:END -->
