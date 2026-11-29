---
id: TASK-233
title: Build tabs turn and glow as the original's sidebar
status: Done
assignee: []
created_date: '2026-11-29T19:35:00Z'
updated_date: '2026-11-29T19:35:00Z'
labels: []
dependencies: []
ordinal: 429000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The sidebar model's infantrybody, vehiclebody and buildingbody carry 100-frame runs, and each tab has its glow mesh (glowinfantry, glowtank, glowbuilding); GAME.EXE reads each icon's GlowMesh and FlareMesh (0x4d0c5e).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The tabs' symbols turn as their model's runs play
- [x] #2 A tab lights its glow while something in it is ready
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Scene::draw_icon_at poses a symbol at a time, fitted by its resting pose; tabs pass the screen clock. Game::tab_has_ready: Buildings with a building ready to place, Vehicles with the superweapon charged; draw_tab_glow draws the model's glow over that tab.
<!-- SECTION:FINAL_SUMMARY:END -->
