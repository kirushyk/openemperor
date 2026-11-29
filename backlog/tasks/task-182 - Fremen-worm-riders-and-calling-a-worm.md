---
id: TASK-182
title: Fremen worm riders and calling a worm
status: Done
assignee: []
created_date: '2026-11-23T22:42:00Z'
updated_date: '2026-11-29T23:10:00Z'
labels: []
dependencies: []
ordinal: 377000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original's worm rider (unitWormRider.cpp 0x222be8; rules MinWormRideWaitDelay/MaxWormRideWaitDelay/WormRiderLifespan 0x2107a4-0x210ac4) and the Fremen Fedaykin calling a worm. Split out of TASK-156; worms themselves are units::Worms.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A Fremen worm rider calls a worm and rides it for its rules' time
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Done as TASK-230 (a7f8a32): the Fedaykin's thumper on sand calls a worm he rides as a WormRider for WormRiderLifespan.
<!-- SECTION:FINAL_SUMMARY:END -->
