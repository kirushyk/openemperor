---
id: TASK-389
title: Line soldiers up out of a barracks as GAME.EXE does
status: Done
assignee: []
created_date: '2026-12-27T10:28:00Z'
updated_date: '2026-12-27T22:32:00Z'
labels: []
dependencies: []
ordinal: 587000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the original, soldiers made with no gathering point set line up perfectly on the grid by the barracks' door, each one stepping only one square aside to make room for the next. Ours gather in a loose crowd. Find in GAME.EXE how a made unit is sent out and how those in its way make room, and do the same.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 How GAME.EXE sends out what is made and makes room for it is found and in docs/game-exe.md
- [x] #2 Soldiers made one after another with no gathering point stand each on a square's own places, stepping aside no more than the original's do
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GAME.EXE lets a soldier out in the middle of the front and gives him the free square nearest the one by the door (0x53df50, 0x562110); nobody standing there moves. Ours does the same, and a soldier passing his own side's standing soldiers no longer shoves them. Test lines up nine made one after another.
<!-- SECTION:FINAL_SUMMARY:END -->
