---
id: TASK-234
title: Surface worms can be fired on
status: Done
assignee: []
created_date: '2026-11-29T23:09:00Z'
updated_date: '2026-11-29T23:09:00Z'
labels: []
dependencies: []
ordinal: 430000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original's SurfaceWorm is a unit with Health 5000 (unitWorm.cpp) that units hurt, going below under SurfaceWormDisappearHealth 25%. Ours could not be hit.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A surface worm can be fired on, by order and by units on their own, and what hits it hurts it
- [x] #2 Hurt enough, it goes below as the rules say
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Worms::embody gives each surface worm a body among the units (Role::SurfaceWorm, NEUTRAL, incidental, its Size 3, 5000, armour None), kept where the worm is; Worms::feel_bodies hands the body's hurt back to the worm, which already sinks below 25%. can_attack lets anyone fire on it unprompted; the body is never drawn, marked on the minimap, deviated, leeched or projected, and goes quietly.
<!-- SECTION:FINAL_SUMMARY:END -->
