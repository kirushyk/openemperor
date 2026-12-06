---
id: TASK-281
title: The Atreides campaign can be played through to the end
status: In Progress
assignee: []
created_date: '2026-12-06T04:39:00Z'
updated_date: '2026-12-06T05:16:00Z'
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
- [ ] #1 Each Atreides mission script on the disc starts and runs without stalling on missing script functions
- [ ] #2 Each can be won: its win condition is reachable
- [ ] #3 The campaign moves from the first battle through every phase to the end
- [ ] #4 A test drives the campaign through to the end
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Done so far (2026-12-06): the Atreides scripts on the disc call 114 functions; of these NewObjectInAPC (the last battle's APCs, 29 calls), AirStrike/AirStrikeDone (ATP1D18GN) and NormalConditionLose (ATENDMission) were not carried out and are now. Still not carried out, none deciding a win: PIPCameraStartRotate/StopRotate/ZoomTo (picture-in-picture camera), SideAIEncounterAttack/Ignore, SideAIBehaviourAggressive/Retreat, SideAIEnterBuilding, Delivery (1 call). AirStrikeDone counts the strike done once none of the side's units is left. ACs 2-4 (each won, the campaign driven to the end by a test) are not done.
<!-- SECTION:NOTES:END -->
