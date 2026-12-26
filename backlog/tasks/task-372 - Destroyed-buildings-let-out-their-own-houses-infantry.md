---
id: TASK-372
title: Destroyed buildings let out their own house's infantry
status: Done
assignee: []
created_date: '2026-12-24T11:57:00Z'
updated_date: '2026-12-24T12:00:00Z'
labels: []
dependencies: []
ordinal: 570000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Tleilaxu turrets and the other minor houses' buildings let out Harkonnen, Atreides or Ordos infantry when destroyed, by the house of the side that has them. GAME.EXE goes by the building type's own House (0x4878b0, 0x484f10).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A destroyed Tleilaxu, Sardaukar, Fremen or Ix building lets out its own house's infantry, as many as its NumInfantryWhenGone
- [x] #2 Harkonnen, Atreides and Ordos infantry come only out of their own house's buildings, whoever has them
- [x] #3 A building of a house with no armed infantry (Guild, Incidental) lets no one out
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::survivor picks the soldier by the building's own house, as GAME.EXE 0x484f10 does (cheapest armed infantry of the type's House): Contaminators, Sardaukar, Fremen warriors, Ix slaves, or no one for the Guild and Incidental. IXRefinery and IXWindtrap now let out their NumInfantryWhenGone. Not done: the original seems to bring them out at about a third of their health on destruction (0x486e5f); ours are whole.
<!-- SECTION:FINAL_SUMMARY:END -->
