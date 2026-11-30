---
id: TASK-236
title: Turning hourglass cursor
status: Done
assignee: []
created_date: '2026-11-30T21:12:00Z'
updated_date: '2026-11-30T21:17:00Z'
labels: []
dependencies: []
ordinal: 432000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The wait cursor shown while a script's scene plays is static; GAME.EXE turns it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The hourglass cursor animates as GAME.EXE's does
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The hourglass's model (CU_Wait_H0) is keyed: its turn over end to end lies between keys, and we held each key till the next, so it snapped. xbf.rs now turns (slerp the shorter way) and moves/stretches (lerp) evenly between keys for every keyed animation; test between_two_keys_an_object_turns_and_moves_evenly. GAME.EXE's CCursor3D (0x4a0885) plays the cursor model's frames from a counter.
<!-- SECTION:FINAL_SUMMARY:END -->
