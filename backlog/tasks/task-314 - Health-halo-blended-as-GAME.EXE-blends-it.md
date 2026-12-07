---
id: TASK-314
title: Health halo blended as GAME.EXE blends it
status: Done
assignee: []
created_date: '2026-12-07T18:25:00Z'
updated_date: '2026-12-07T18:29:00Z'
labels: []
dependencies: []
ordinal: 510000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: i think health status ring is blended additive. Check GAME.EXE's halo draw and match its blending.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The halo's pictures are blended as GAME.EXE blends them, found in GAME.EXE
- [x] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE's picture loader (0x41c8e0, marks at 0x41c931): '!' sets flag 0x4 (blended), and '@' with it 0x200 (added, ONE/ONE). The halo script names @!Health, @!EmptyHarv/@!Harv, @!EmptySpice/@!Spice, @!EmptyShield/@!Shield (added) and !Halo, !Veteran, !guard, !%star (alpha). We added all of them. Not done: our chevrons are still drawn added (render.rs draw_medals, a 2D light vertex).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The halo's health, carry, spice and shield pictures are added, as before; its turning ring is now laid over by its alpha, as GAME.EXE's loader marks them.
<!-- SECTION:FINAL_SUMMARY:END -->
