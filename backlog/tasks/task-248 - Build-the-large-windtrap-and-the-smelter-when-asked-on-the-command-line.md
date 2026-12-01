---
id: TASK-248
title: Build the large windtrap and the smelter when asked on the command line
status: Done
assignee: []
created_date: '2026-12-01T23:14:00Z'
updated_date: '2026-12-01T23:14:00Z'
labels: []
dependencies: []
ordinal: 444000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original's rules leave HK/AT/OR LaWindtrap and Smelter commented out, though the disc has their models. Add --large-windtraps and --smelters to put them in the Buildings menu, with their commented-out rules' figures.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 --large-windtraps puts the large windtrap in the Buildings menu, making 500 power and needing a barracks
- [x] #2 --smelters puts the smelter in the Buildings menu, using 30 power and needing a hangar
- [x] #3 Without the options neither is on offer
- [x] #4 Each house's is drawn with the disc's model
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Added Role::LaWindtrap and Role::Smelter with the commented-out rules' figures (cost, health, power, plot, occupy grid, debris, prerequisite), the disc's models for each house and the icons the disc has. --large-windtraps and --smelters fill Game::cut_buildings, which the Buildings menu adds to the house's own. Tests: the menu offers them only when asked and they can be put down; the disc has each house's model.
<!-- SECTION:FINAL_SUMMARY:END -->
