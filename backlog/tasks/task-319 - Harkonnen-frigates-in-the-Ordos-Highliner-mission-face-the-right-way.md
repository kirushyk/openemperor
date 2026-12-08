---
id: TASK-319
title: Harkonnen frigates in the Ordos Highliner mission face the right way
status: To Do
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-08T04:11:00Z'
labels: []
dependencies: []
ordinal: 515000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the Harkonnen frigates in the Ordos Highliner mission face opposite directions.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The frigates face as the mission/GAME.EXE has them
- [ ] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Findings: GAME.EXE turns a map object's facing into its model's front with 0x4c33c0: 0 -> -z, 1 -> +x, 2 -> +z, 3 -> -x. Ours (Facing::numbered) agrees on 1 and 3 and has 0 and 2 the other way. The Ordos Heighliner's HK frigates face 3,0,2,2 (AT ones 1,2,1). But facing 0 is the designers' default for 297 of 401 pre-placed buildings, so swapping 0 and 2 turns every pre-placed base round; needs a look in game before changing.
<!-- SECTION:NOTES:END -->
