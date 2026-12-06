---
id: TASK-281
title: The Atreides campaign can be played through to the end
status: Done
assignee: []
created_date: '2026-12-06T04:39:00Z'
updated_date: '2026-12-06T05:39:00Z'
labels: []
dependencies: []
ordinal: 477000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Every battle the Atreides campaign can bring, the start, each territory's attack and defence scripts by phase, the Heighliner, the defence of Caladan, the homeworld assaults and the last battle, must start, run its script without stalling, and be winnable; and the campaign map must lead from each to the next up to the end.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each Atreides mission script on the disc starts and runs without stalling on missing script functions
- [x] #2 Each can be won: its win condition is reachable
- [x] #3 The campaign moves from the first battle through every phase to the end
- [x] #4 A test drives the campaign through to the end
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Done so far (2026-12-06): the Atreides scripts on the disc call 114 functions; of these NewObjectInAPC (the last battle's APCs, 29 calls), AirStrike/AirStrikeDone (ATP1D18GN) and NormalConditionLose (ATENDMission) were not carried out and are now. Still not carried out, none deciding a win: PIPCameraStartRotate/StopRotate/ZoomTo (picture-in-picture camera), SideAIEncounterAttack/Ignore, SideAIBehaviourAggressive/Retreat, SideAIEnterBuilding, Delivery (1 call). AirStrikeDone counts the strike done once none of the side's units is left. ACs 2-4 (each won, the campaign driven to the end by a test) are not done.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Each Atreides battle on the disc (54: the start, every territory's attack and defence by phase, the Heighliner, Save the Duke, both homeworld assaults and the last battle) was gone into with the new --try-missions atreides, its script run for three minutes and then its enemies wiped out: every one is won, none ends by itself or stalls. That found and fixed: NewObjectInAPC, AirStrike, AirStrikeDone and NormalConditionLose are keywords on the disc (128 up), not functions, so they were never reached; MissionOutcome only marks the objective, which GAME.EXE picks the debriefing by (0x4f3191, 0x47f390, 0x4921b9), and no longer ends the battle (ATP1D6FR and ATP1M1FR set it at their start and were won at once; ATP1M16AT was lost); ATP2M13IX's 50000000000 overflowed, now read saturated as the C runtime does and summed wrapping as 32-bit sums do. A test drives the Atreides campaign won battle by battle from the first battle through phases 1, 10, 2, 11, 3, 12 and 13 to Won, every tech level reached. Still not carried out, none deciding a battle: SideAIBehaviourAggressive/Retreat/Defensive, SideAIEncounterIgnore, PIPCameraStartRotate/StopRotate/ZoomTo.
<!-- SECTION:FINAL_SUMMARY:END -->
