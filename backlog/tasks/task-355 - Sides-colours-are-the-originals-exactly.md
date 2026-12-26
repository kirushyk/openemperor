---
id: TASK-355
title: Sides' colours are the original's exactly
status: Done
assignee: []
created_date: '2026-12-22T19:36:00Z'
updated_date: '2026-12-22T20:25:00Z'
labels: []
dependencies: []
ordinal: 553000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Check every side colour against the original's data and match.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 It is as GAME.EXE does it, by its rules, data and disassembly
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Checked, nothing to change: our eight side colours are exactly ArtIni.txt's Side 0-7 Recolor, and our recolouring (pure-blue texels times the colour, by the blue's strength) is GAME.EXE's (0x4fb626: b*R>>8, b*G>>8, b*B>>8) to within rounding; the framebuffer is non-sRGB as the original's. Test reading ArtIni.txt off the disc: each_sides_colour_is_the_recolor_the_discs_artini_gives_it.
<!-- SECTION:FINAL_SUMMARY:END -->
