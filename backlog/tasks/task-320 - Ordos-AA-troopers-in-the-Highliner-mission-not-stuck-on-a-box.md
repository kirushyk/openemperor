---
id: TASK-320
title: Ordos AA troopers in the Highliner mission not stuck on a box
status: Done
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-08T04:19:00Z'
labels: []
dependencies: []
ordinal: 516000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: two Ordos AA troopers in the Highliner mission appear trapped on top of a box and cannot be used.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 They stand where they can move and be used
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Two AA troopers and an engineer of the Ordos Highliner's start were put on one-square crate tops with cliff all round (heights 236/198/208 on a 160 deck). Terrain now flood-fills its route grid into stretches of ground per way of going (regions, sharing one step rule with the route search); find_slots takes only squares joined to the point, and nearest_walkable only places one can set off from. All the start's units now stand on the deck. Test: a_lone_square_walled_round_joins_no_ground_and_nobody_is_put_on_it.
<!-- SECTION:FINAL_SUMMARY:END -->
