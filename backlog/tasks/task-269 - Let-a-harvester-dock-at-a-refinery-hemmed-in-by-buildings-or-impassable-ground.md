---
id: TASK-269
title: Let a harvester dock at a refinery hemmed in by buildings or impassable ground
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-03T23:59:00Z'
labels: []
dependencies: []
ordinal: 465000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: a harvester should be able to dock even if everything near a refinery is built over or impassable; the refinery's own space should be enough.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A harvester reaches and docks at a refinery whose surroundings are all built over or impassable, using only the refinery's own cells
- [x] #2 A test hems a refinery in and has a harvester unload there
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Docking already works with only the refinery's own room: two new tests hem a refinery in, one with factories all round but for a lane, one with cliffs all round but for a corridor to its kept-clear rows, four harvesters taking turns. What let a refinery be cut off was placement checking only its plot, so its kept-clear rows could fall on cliffs or under buildings; since c394a23 (TASK-268) a refinery goes up only where those rows are free rock.
<!-- SECTION:FINAL_SUMMARY:END -->
