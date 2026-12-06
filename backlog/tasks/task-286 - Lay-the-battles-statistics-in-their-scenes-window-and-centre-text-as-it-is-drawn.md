---
id: TASK-286
title: >-
  Lay the battle's statistics in their scene's window and centre text as it is
  drawn
status: Done
assignee: []
created_date: '2026-12-06T08:13:00Z'
updated_date: '2026-12-06T08:13:00Z'
labels: []
dependencies: []
ordinal: 482000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Battle Statistics table ran past the SCORE scene's window, and centred titles stood left of the middle: they were centred on the built-in font's width though drawn in the narrower lettering of the disc.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The title, the outcome and the table stand at SCORE.XBF's #title01, #accept and inside its textbox window at any aspect
- [x] #2 Centred text is centred on the width it is drawn at, in the disc's lettering when read
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
draw_battle_stats lays its rows over SCORE_WINDOW (textbox measured off the disc: x -0.230..0.210, y 0.274..0.781 of the height), title and outcome at #title01 and #accept. text_centered centres on drawn_width, the lettering's own width where it is narrower than the room. Checked by rasterising the screen at 1440x900.
<!-- SECTION:FINAL_SUMMARY:END -->
