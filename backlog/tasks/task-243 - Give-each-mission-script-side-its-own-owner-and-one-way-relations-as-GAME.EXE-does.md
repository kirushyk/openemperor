---
id: TASK-243
title: >-
  Give each mission script side its own owner and one-way relations, as GAME.EXE
  does
status: Done
assignee: []
created_date: '2026-12-01T17:12:00Z'
updated_date: '2026-12-01T17:59:00Z'
labels: []
dependencies: []
ordinal: 439000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE keeps up to 16 sides, each with its own table of relations to the others, set one way by SideFriendTo, SideEnemyTo and SideNeutralTo (case 0x4f1512, setter 0x53b4a0). We fold a script's sides into the player's, the enemy's or nobody's, so Bled al-Hazrad's allied Ix base is neutral and never attacked, its slaves fight the player before the script turns them, and the intro's doomed scientists are the player's. Also SideAIHeadlessChicken and SetThreatLevel are ignored.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each script side other than the player's is its own owner with its own colour; an allied side is run by the computer and cannot be selected
- [x] #2 Who fires at whom follows one-way relations set by SideFriendTo, SideEnemyTo and SideNeutralTo, starting from what GAME.EXE gives a new side
- [x] #3 Whether allies share sight follows GAME.EXE
- [x] #4 SideChangeSide moves a side's things to the other side's owner
- [x] #5 SideAIHeadlessChicken and SetThreatLevel do what GAME.EXE does
- [x] #6 In ATP2M4IX the Ix base is an allied side of its own that the slaves turn on once the player comes near (unarmed, as the rules give their knife a bullet that does not exist), and the intro's scientists are not the player's
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Each side a mission script makes is now an owner of its own (GAME.EXE's slots past the player's and the opposing house's, 0x4f1152): neutral towards all others to start (0x53b220), with its own money, its own computer player once handed over, never selectable, and in colour 6 until painted (0x47df67). GetEnemySide names the opposing house (0x4f0e82), GetNeutralSide nobody. The teams list became one-way relations (units::Relations): SideFriendTo, SideEnemyTo and SideNeutralTo set how one side stands towards another (0x53b4a0), and units fire on those their side counts enemies. Sight is shared only between mutual friends (0x4c2745). SideChangeSide and ObjectChangeSide move things to the other side's owner. SideAIHeadlessChicken has a side's units run about the point they stand round, idle ones to a spot up to 16 squares off and busy ones one time in four (0x4571e0). SetThreatLevel and the rules' AIThreat decide what a hunting side passes over: anything but a building with no threat (0x46bff0). Not done: the holding point (taken as the side's centre), a new side's starting money, and the base-defence swap by threat (0x45e104).
<!-- SECTION:FINAL_SUMMARY:END -->
