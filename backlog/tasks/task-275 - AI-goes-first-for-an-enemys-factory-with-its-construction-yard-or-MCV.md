---
id: TASK-275
title: AI goes first for an enemy's factory with its construction yard or MCV
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-04T00:29:00Z'
labels: []
dependencies: []
ordinal: 471000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the AI prefer to eliminate the enemy's combination of a factory and a construction yard or MCV.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The AI's attacks choose an enemy's factory and construction yard or MCV before other targets
- [x] #2 A test checks the choice of target
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Strategy::press_on: an attacker with no enemy unit in sight goes for the nearest factory or yard/MCV of an enemy that has both (rebuilds), turning to it even from another building it was after; otherwise the nearest building as before. Test: with the yard it picks the factory over a nearer refinery; without, the refinery. The module's doc now covers the new behaviours of TASK-270 to 275.
<!-- SECTION:FINAL_SUMMARY:END -->
