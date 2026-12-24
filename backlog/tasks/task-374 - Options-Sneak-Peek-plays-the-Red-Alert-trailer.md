---
id: TASK-374
title: Options' Sneak Peek plays the Red Alert trailer
status: Done
assignee: []
created_date: '2026-12-24T12:46:00Z'
updated_date: '2026-12-24T12:53:00Z'
labels: []
dependencies: []
ordinal: 572000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Sneak Peek tab in Options shows a placeholder. The original plays the movie its MOVIES.TXT calls SneakPeek: SNEKPEAK.BIK on the first disc, the trailer of Red Alert 2: Yuri's Revenge.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Clicking Sneak Peek in Options plays SNEKPEAK.BIK off the first disc
- [x] #2 Once the movie is over or skipped, Options is back with the tab selected before
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Play it through Game::play_movie, as the Credits tab does its own; drop the tab's placeholder; test beside the credits tab's.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Sneak Peek tab plays the movie MOVIES.TXT calls SneakPeek (SNEKPEAK.BIK) through Game::play_movie, as Credits does; its placeholder is gone. A test covers the tab, the movie ending or being skipped, and the way back to Options. src/video.rs decoded the disc's file to its end with its sound (640x480, 239 s); not watched in the running game. The only failing test is render::original::scratch_measure, a measuring test in progress that is not part of this task.
<!-- SECTION:FINAL_SUMMARY:END -->
