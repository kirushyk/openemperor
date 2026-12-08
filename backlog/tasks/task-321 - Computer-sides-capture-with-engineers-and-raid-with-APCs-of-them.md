---
id: TASK-321
title: Computer sides capture with engineers, and raid with APCs of them
status: Done
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-08T04:31:00Z'
labels: []
dependencies: []
ordinal: 517000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the enemy use engineers to capture our or other sides' buildings, and sometimes send several APCs full of engineers to assault a base at once.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Computer sides send engineers, sometimes several loaded APCs at once, to capture enemy buildings
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Beyond the original: GAME.EXE's ai.ini gives Special units (engineers) a share of 0, so its computer makes none; ours does, as asked. Engineers are in OPPONENT_BUILDS; in a wave an engineer goes for the nearest enemy building it can take instead of fighting. Now and then (2% a second) a side with at least two empty APCs and engineers enough at its rally point puts them aboard (Strategy::raids, saved); once loaded, the APCs drive to the nearest capturable enemy building, let the engineers out within 271.5 of it, set them on it and join the attack. Test: now_and_then_apcs_full_of_engineers_raid_an_enemy_building_and_take_it. The starport test now clears enemy engineers while its frigate comes, as they took the starport.
<!-- SECTION:FINAL_SUMMARY:END -->
