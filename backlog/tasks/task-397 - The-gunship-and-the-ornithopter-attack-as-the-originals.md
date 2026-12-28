---
id: TASK-397
title: The gunship and the ornithopter attack as the original's
status: Done
assignee: []
created_date: '2026-12-28T15:55:00Z'
updated_date: '2026-12-28T19:12:00Z'
labels: []
dependencies: []
ordinal: 595000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Each has an attack of its own in GAME.EXE instead of the fliers' 0x565480: the gunship's in unitGunship.cpp (its update up to 0x56a627, going round its target by 0x569ac0), the ornithopter's in unitOrni.cpp (up to 0x56f7e8): it levels its nose at the target, counts the updates it has had it in reach (+0x280) and past 80 goes on by 0x56e9d0, to a side taken by chance (+0x284). Ours have the common way. Found so far; the two functions are still to be read.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A gunship moves and fires round its target as GAME.EXE's does
- [x] #2 An ornithopter makes its runs at a target as GAME.EXE's does
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The gunship fires, then loops away and back before it fires again; ornithopters take places about their target, fire for 80 updates in reach and slide round it for 20. Read from unitGunship.cpp and unitOrni.cpp, described in docs/game-exe.md. Left: without an order to attack neither uses these ways, and the lean in slides has no cap.
<!-- SECTION:FINAL_SUMMARY:END -->
