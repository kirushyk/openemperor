---
id: TASK-325
title: Halo's added rings show only their rings, not a filled square
status: Done
assignee: []
created_date: '2026-12-08T05:47:00Z'
updated_date: '2026-12-08T05:52:00Z'
labels: []
dependencies: []
ordinal: 521000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the health circle is still a square filled fully, to the bottom, and behind the unit. Cause: see_through gives fully transparent pixels the mean color of what shows, and the @-marked pictures (Health, Carry, Spice, Shield) are added whole whatever their alpha, so their black squares showed in their ring's color.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The halo's added pictures keep their black where they are black, so only their rings show
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The halo's @-marked pictures (Health, Carry, Spice, Shield), added whole whatever their alpha, are kept opaque when read, so see_through no longer gives their black the mean color of their ring and the square no longer shows; only the rings add light. The !-only pictures keep the alpha GAME.EXE's loader gives them. Test: the_halo_on_the_disc_is_laid_out_by_its_script checks @!Health's corner and middle are black and its ring green.
<!-- SECTION:FINAL_SUMMARY:END -->
