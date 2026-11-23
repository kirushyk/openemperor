---
id: TASK-156
title: Sandworms on every map
status: Done
assignee: []
created_date: '2026-11-23T14:32:00Z'
updated_date: '2026-11-23T22:42:00Z'
labels: []
dependencies: []
ordinal: 156000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original's worms: the rules' MaximumSurfaceWorms, ChanceOfSurfaceWorm, ChanceOfVerticalWorm, SurfaceWormMinLife/MaxLife, SurfaceWormDisappearHealth, MinimumTicksWormCanAppear, WormAttractionRadius (file 0x21135c-0x2118d4), each kind's TastyToWorms and WormAttraction (0x21bf3c, 0x21c004), and the code: AiSurfaceWorm.cpp (0x1eade0), the vertical worm ('Vertical Worm: Finding target' 0x1eda04, used at 0x6cc57), CAiWormManager (0x1eda88, used at 0x6d9b2) with its WormSign message (0x1eda7c), unitWorm.cpp (0x222bc0, used from 0x171578) and the worm rider (unitWormRider.cpp 0x222be8; rules MinWormRideWaitDelay/MaxWormRideWaitDelay/WormRiderLifespan 0x2107a4-0x210ac4). TASK-87 is the tutorial's one scripted worm. Offsets are into GAME.EXE as Game1.cab holds it (2 449 408 bytes); add 0x400000 for the address in memory. The map is docs/game-exe.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Worms surface and strike on sand as the rules' chances and figures say, drawn to what is tasty to them
- [x] #2 The battlefield says wormsign when one comes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AC3 (worm riders) moved to TASK-182, as asked to leave Fedaykin calling for later.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
units::Worms carries out the original's worm manager (0x46d780): after MinimumTicksWormCanAppear updates, one-in-ChanceOfSurfaceWorm a surface worm comes up in the middle half of the map (at most MaximumSurfaceWorms), lives SurfaceWormMinLife..MaxLife updates or until below SurfaceWormDisappearHealth, goes for the first tasty unit on sand within 4×ViewRange squares and bites with Worm_B (1000 HEAT, every 100 updates), else is drawn by WormAttraction within WormAttractionRadius (twice for moving units), else wanders; one-in-ChanceOfVerticalWorm a big worm comes up under the most drawn 8-square cell if its best unit pulls over 10. TastyToWorms/WormAttraction per kind, Stealthed and flying units ignored. Wormsign: 'Wormsign' (UI-G096) and a radar flash when one comes, 'Worm attack' (UI-G098) when one eats the player's; the disc's IN_SurfaceWorm, IN_BigWorm and SFX_Wormsign_0-3 models drawn with their sounds. Tests in units, game and mission.
<!-- SECTION:FINAL_SUMMARY:END -->
