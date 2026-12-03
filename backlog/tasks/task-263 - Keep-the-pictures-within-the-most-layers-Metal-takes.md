---
id: TASK-263
title: Keep the pictures within the most layers Metal takes
status: Done
assignee: []
created_date: '2026-12-03T02:50:00Z'
updated_date: '2026-12-03T02:50:00Z'
labels: []
dependencies: []
ordinal: 459000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With the models' particle pictures the pictures reached 2062 layers and Metal refused the array (at most 2048): each sidebar symbol and tab glow gave all the sidebar model's textures to the backend again.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Frontend scenes showing the same texture share its layers
- [x] #2 The pictures with any map's ground fit within 2048 layers, checked by a test
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
frontend::Given keeps each frontend texture's layers by name, so the menu, cursors, sidebar frame, symbols and tab glows share them: 2035 layers fell to 1265. A disc test checks the pictures with each map's ground fit Metal's 2048.
<!-- SECTION:FINAL_SUMMARY:END -->
