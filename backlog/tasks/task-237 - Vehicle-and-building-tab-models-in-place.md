---
id: TASK-237
title: Vehicle and building tab models in place
status: Done
assignee: []
created_date: '2026-11-30T21:12:00Z'
updated_date: '2026-11-30T21:23:00Z'
labels: []
dependencies: []
ordinal: 433000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The 3D models turning on the vehicles and buildings tabs are shifted off their places.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each tab's turning model sits where GAME.EXE draws it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The sidebar model's vehiclebody and buildingbody runs carry them from their tab to the sidebar's middle (frame 48) and back while they turn; we fitted them as they end but drew them along the way, so they wandered off their tabs. draw_icon_at now poses each part turning where it ends (Scene::posed_staying); test the_tabs_symbols_turn_in_their_tabs_without_wandering_off.
<!-- SECTION:FINAL_SUMMARY:END -->
