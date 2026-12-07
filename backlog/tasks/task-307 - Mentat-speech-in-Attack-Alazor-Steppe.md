---
id: TASK-307
title: Mentat speech in Attack Alazor Steppe
status: Done
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-07T15:16:00Z'
labels: []
dependencies: []
ordinal: 503000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the Mentat's voice was absent in the Atreides Alazor Steppe mission; maybe the disc was unmounted.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The mission's spoken lines play with the disc mounted, or the cause is found
- [x] #2 A test covers what was wrong, if anything
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Cause: a mission's spoken lines come from its house disc's DIALOG.BAG (sounds.rs HOUSE_DIALOG_BAG); with only disc 1 (EMPEROR1) mounted, the Atreides missions' Mentat lines have nothing to play. No code change; mount the Atreides disc. (GAME.EXE would ask for the disc instead.)
<!-- SECTION:FINAL_SUMMARY:END -->
