---
id: TASK-200
title: Mentat stops talking on leaving a battle
status: Done
assignee: []
created_date: '2026-11-24T19:49:00Z'
updated_date: '2026-11-24T19:55:00Z'
labels: []
dependencies: []
ordinal: 395000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Mentat's lines keep playing after quitting to the menu or starting another battle
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Leaving a battle stops its mission speech
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Game::battle() tells battles apart (a count of battles begun). When it changes, leaving for the menus or starting another battle, the Mentat's line is stopped (new oe_stop_line) and his waiting lines dropped.
<!-- SECTION:FINAL_SUMMARY:END -->
