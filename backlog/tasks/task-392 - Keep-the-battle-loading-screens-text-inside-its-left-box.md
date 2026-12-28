---
id: TASK-392
title: Keep the battle loading screen's text inside its left box
status: Done
assignee: []
created_date: '2026-12-27T18:00:00Z'
updated_date: '2026-12-27T22:02:00Z'
labels: []
dependencies: []
ordinal: 590000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On the battle loading screen the briefing's text runs down out of the box at the left.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The text of every mission's loading screen stays inside its box, shown as GAME.EXE shows it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GAME.EXE's list boxes: rows of 30 times the box's Size (0.6 the list, 0.8 the briefing), as many as fit and no scrolling. draw_loading now lays both out so (hud::TextBox); seen on the loading screen, and a test holds the rows inside on every screen size.
<!-- SECTION:FINAL_SUMMARY:END -->
