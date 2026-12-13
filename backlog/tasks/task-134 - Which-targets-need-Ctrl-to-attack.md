---
id: TASK-134
title: Which targets need Ctrl to attack
status: Done
assignee: []
created_date: '2026-11-22T01:14:00Z'
updated_date: '2026-12-13T03:40:00Z'
labels: []
dependencies: []
ordinal: 134000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
As remembered, hanged figures (gallows) could not be attacked without Ctrl. Check whether the rules have such a flag and where else it applies, and follow it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Everything it marks is attacked only with Ctrl
- [x] #2 Tests cover it
- [x] #3 What GAME.EXE goes by to ask for Ctrl is found and noted: the sides' relation, there being no rules flag
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
No rules key found: the gallows' sections have House Incidental, CountsForStats FALSE, no ExplosionType; the factory frigates CanBeEngineered FALSE, Factory TRUE. Their models have SLCT boxes. Ours: every neutral thing is attacked by a plain click. Asked the user which things need Ctrl in the original.

GAME.EXE (file offsets; +0x400000 for the address; map in docs/game-exe.md): the cursor names table (0x1f4898-0x1f4b64: CATTACK, CMOVE, ATTACK_RADAR...) and the cursors' models cursors\CU_%s_H0.XBF (0x1f4b6c).

2026-12-13, from disassembling GAME.EXE: there is no rules flag. 0x4ba100 offers an attack without Ctrl only on a side that is an enemy (0x597750); things no side owns belong to side 15, made neutral to all at 0x4e65a0. Ctrl is bit 2 of 0x812e1c. Details in docs/game-exe.md, 'What the cursor does over a thing'.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
What is nobody's (gallows, barrels, trees, wrecks, houses, a map's neutral frigates) is attacked only with Control held, as GAME.EXE's neutral side 15; sandworms are still attacked plainly. The original has no rules flag for it: it goes by the sides' relation.
<!-- SECTION:FINAL_SUMMARY:END -->
