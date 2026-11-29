---
id: TASK-232
title: Mentat pauses with the game
status: Done
assignee: []
created_date: '2026-11-29T19:27:00Z'
updated_date: '2026-11-29T19:30:00Z'
labels: []
dependencies: []
ordinal: 428000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Mentat's line keeps playing while the battle is paused by Esc; it should pause with it and go on where it stopped when the battle resumes
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Pausing the battle by Esc pauses the line being said
- [x] #2 Resuming the battle goes on with the line where it stopped
- [x] #3 No new Mentat line starts while paused, and his waiting lines are not dropped
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
While Game::is_paused() holds (Esc menu, its options, or the Pause key), main.rs holds the line channel through a new oe_pause_line (AudioQueuePause / AudioQueueStart on macOS, no-ops elsewhere), pushes the Mentat's end time on by each paused frame, and starts none of his waiting lines; on resuming he goes on where he stopped. Landed in f2ff611 alongside the elite Sardaukar.
<!-- SECTION:FINAL_SUMMARY:END -->
