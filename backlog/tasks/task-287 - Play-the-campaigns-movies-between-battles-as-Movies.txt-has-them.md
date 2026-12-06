---
id: TASK-287
title: Play the campaign's movies between battles as Movies.txt has them
status: Done
assignee: []
created_date: '2026-12-06T10:51:00Z'
updated_date: '2026-12-06T10:52:00Z'
labels: []
dependencies: []
ordinal: 483000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After a campaign battle's statistics, play the movies the original plays: a new phase's start, a phase lost, a homeworld warning, and the house's victory or loss, chained as Movies.txt chains them, before the map.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Movies.txt is read with its names, categories and chains
- [x] #2 A new phase, a loss, a warning and the end each bring their movies
- [x] #3 Each movie plays from the installed or house disc and a key or click goes on to the next, then the map
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Movies.txt is parsed in campaign.rs; Campaign::interlude picks the phase-start, phase-failed, HouseWarning, HouseWon or HouseLost chain with the original's variant letters; game.rs plays them as Screen::Interlude before the map; main.rs opens each from INSTALL/DATA/MOVIES or the house disc.
<!-- SECTION:FINAL_SUMMARY:END -->
