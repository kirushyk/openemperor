---
id: TASK-205
title: Harvester sent home goes on harvesting
status: Done
assignee: []
created_date: '2026-11-24T22:24:00Z'
updated_date: '2026-11-24T22:50:00Z'
labels: []
dependencies: []
ordinal: 400000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A harvester sent home should still unload and go back to harvesting, as the original and the rules have it
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A harvester sent home unloads and goes back to its sand
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Sent home (H), a harvester now goes on with its work: one carrying spice goes back to a refinery to unload, then out to its sand; an empty one carries on. Others go home as before. GAME.EXE has a 'Home' key command; its handler was not traced, so this is our reading.
<!-- SECTION:FINAL_SUMMARY:END -->
