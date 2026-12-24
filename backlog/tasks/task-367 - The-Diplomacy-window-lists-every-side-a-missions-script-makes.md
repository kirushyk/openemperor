---
id: TASK-367
title: The Diplomacy window lists every side a mission's script makes
status: Done
assignee: []
created_date: '2026-12-24T11:52:00Z'
updated_date: '2026-12-24T12:02:00Z'
labels: []
dependencies: []
ordinal: 565000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: in the Atreides final mission Diplomacy lists one opponent, a red Enemy, though green, violet and other enemies are on the map. ATENDMission makes eight sides besides GetEnemySide's and paints them with SetSideColor; the window knows only the player and owner 1, and shows owner 1 in its house's colour, not the painted one.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every side a script made that is the player's enemy or ally and has something standing is listed, in the colour it is painted
- [x] #2 The enemy's row is in the colour the script painted its side
- [x] #3 Sides alike in colour and stance share a row, so every mission's rows fit the window
- [x] #4 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Game::diplomacy_rows() lists stats_rows and then the enemies and allies among the script's sides while they have anything standing; sides of one colour and stance share a row, with their money added up. The enemy's row takes the colour SetSideColor gave GetEnemySide's side. Checked with the disc's data, 20 s into each of 156 missions: seven rows at most (the window holds eight); ATENDMission lists green, violet, red, cyan and yellow enemies and a yellow ally. Test: diplomacy_lists_the_sides_a_script_makes_in_the_colours_it_paints_them.
<!-- SECTION:FINAL_SUMMARY:END -->
