---
id: TASK-220
title: 'Keep a big skirmish smooth: no needless work each update'
status: Done
assignee: []
created_date: '2026-11-28T04:00:00Z'
updated_date: '2026-11-28T04:00:00Z'
labels: []
dependencies: []
ordinal: 415000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Eight sides with 30 units each ran one core at 100%: separating units tested every pair, placing buildings made up rules names for every square, and the script's sight checks were quadratic.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Units too far apart to touch are passed over before anything else in separate
- [x] #2 A building's Occupy rows are looked up once per kind and house, and kept-clear squares only for buildings near the square
- [x] #3 An 8-side skirmish with 30 units each runs its simulation in under 3 ms an update after four minutes (was 22 ms)
- [x] #4 Tests pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Profiled with sample: a mission spent most simulation time in separate (every pair, radius worked out per pair), and an 8-side skirmish after about 4 minutes spent 95% of each update in can_place_building -> cell_is_free -> squares_kept_clear -> occupy -> rules_name (format! per call) as the computer players searched for room. Fixes: separate passes over pairs beyond their reach (sphere, or building plot) first; occupy caches per (role, house) in a thread_local; cell_is_free looks at kept-clear squares only within MOST_OCCUPY_ROWS of a plot; the mission's in_sight_of works out who is seen once per check. Skirmish update 22 ms -> 2.7 ms; mission process CPU 46% -> 26%.
<!-- SECTION:FINAL_SUMMARY:END -->
