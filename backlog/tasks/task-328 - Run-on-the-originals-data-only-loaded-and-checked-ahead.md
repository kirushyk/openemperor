---
id: TASK-328
title: Run on the original's data only, loaded and checked ahead
status: Done
assignee: []
created_date: '2026-12-13T10:49:00Z'
updated_date: '2026-12-13T12:52:00Z'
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
- [x] #1 Started without the original's data, or with some of it missing, the game says what is missing and does not go on
- [x] #2 Our own stand-in models, textures, generated pictures and UI, and the code only they use, are gone
- [x] #3 What the menus need is loaded before they show, and what a battle needs while its loading screen shows; nothing switches from a stand-in to the original's on screen
- [x] #4 All the resources needed are checked for in advance, before the screens that need them
- [x] #5 Tests cover the check with resources missing and present, and all tests pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The game runs on the original's data alone. needed.rs looks for about 400 files by name in under a tenth of a second before the window opens: each module lists what it needs (maps, campaign, models, pictures, menu scenes, cursors, sounds, movies). Anything missing, or no first disc, is told on the terminal and in a system message box, and the game ends; so does a file that cannot be read later. The models, pictures, menus and sounds are read while the intro plays, and the menu waits for them; a battle's ground is read while its loading popup shows, which stands short of closing until it is ready. Reading for the menus fell from 11 s to about 2.3 s, as the interface archive is unpacked once. Gone: our models, ground, planet, sky, cursors, pixel font, symbols, effects, ragdolls, shatter pieces, eruptions, sprays, welding, drill and smoke stand-ins, and docs/vehicles.md. Added from the disc: the Ordos ADP's rockets and the Eye in the Sky's bombs. The save version is now 5 and the network version 2. Tests: 1138 pass; two linked copies stay in step on the disc's data; every --try-missions battle ends as it did before.
<!-- SECTION:FINAL_SUMMARY:END -->
