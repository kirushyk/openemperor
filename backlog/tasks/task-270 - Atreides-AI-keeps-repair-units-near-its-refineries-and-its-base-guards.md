---
id: TASK-270
title: Atreides AI keeps repair units near its refineries and its base guards
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-04T00:06:00Z'
labels: []
dependencies: []
ordinal: 466000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the Atreides AI have some repair units near refineries and near the units that guard its base.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The Atreides AI builds repair units and stations some near its refineries and some near its base guards
- [x] #2 Damaged units near them are repaired; a test checks the stationing
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Opponents that can make repair vehicles keep two per refinery (OPPONENT_ECONOMY). Strategy::post_repairers posts idle ones in turn by each refinery and by the rally point where the home army waits; from there the existing rush_to_the_hurt sends them to the hurt within 10 tiles. Tests: posts in turn (strategy), an Atreides opponent orders them (game).
<!-- SECTION:FINAL_SUMMARY:END -->
