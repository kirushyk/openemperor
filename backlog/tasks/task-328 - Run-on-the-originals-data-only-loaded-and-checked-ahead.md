---
id: TASK-328
title: Run on the original's data only, loaded and checked ahead
status: To Do
assignee: []
created_date: '2026-12-13T10:49:00Z'
labels: []
dependencies: []
ordinal: 526000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The user asked (2026-12-13): no models, textures, generated stand-ins or UI of ours without the original's data; the game does not run without it. Delete what stands in for it, load what a screen needs before that screen, what a battle needs on its loading screen, and never switch in flight. Check for all the necessary resources smartly in advance. To be done after TASK-327 and TASK-177 with its subtasks are done, tested, committed and pushed.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Started without the original's data, or with some of it missing, the game says what is missing and does not go on
- [ ] #2 Our own stand-in models, textures, generated pictures and UI, and the code only they use, are gone
- [ ] #3 What the menus need is loaded before they show, and what a battle needs while its loading screen shows; nothing switches from a stand-in to the original's on screen
- [ ] #4 All the resources needed are checked for in advance, before the screens that need them
- [ ] #5 Tests cover the check with resources missing and present, and all tests pass
<!-- AC:END -->
