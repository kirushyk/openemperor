---
id: TASK-361
title: First-run screen to import the discs
status: Done
assignee: []
created_date: '2026-12-22T19:47:00Z'
updated_date: '2026-12-22T20:21:00Z'
labels: []
dependencies: []
ordinal: 559000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When no disc 1 data is found, the game opens a screen that lists the discs and images it can see and imports them, instead of refusing to start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The screen opens without any original data
- [x] #2 It imports from what it lists or a path typed in, with progress
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
With no first disc found, main opens the window on first_run::FirstRun instead of refusing: it lists the game's discs mounted and the images or disc folders in the home folder, Downloads, Desktop, Documents, Movies and Games (one folder down), each disc once and picked; a path typed in and Enter adds what is there; Import copies the picked ones on a thread with a progress bar, and the game then goes on in the same window. Layout in menu::first_run_layout, drawing in render::build_first_run_frame with the system's monospace font only (no original data yet). Seen on macOS. On Linux and Windows the shims draw no system font yet, so the screen would show no text: noted on TASK-363.
<!-- SECTION:FINAL_SUMMARY:END -->
