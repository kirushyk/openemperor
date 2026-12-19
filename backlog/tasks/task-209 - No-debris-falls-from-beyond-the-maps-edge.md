---
id: TASK-209
title: No debris falls from beyond the map's edge
status: Done
assignee: []
created_date: '2026-11-24T22:24:00Z'
updated_date: '2026-12-19T12:29:00Z'
labels: []
dependencies: []
ordinal: 404000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Falling debris shows from outside the map's edge
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Nothing is drawn falling beyond the map's edge
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Debris pieces were already dropped once they leave the map (3c24451, after this task was filed). What still fell beyond the edge were shot-down aircraft's wrecks, drifting on with their speed and trailing smoke: fall_wrecks now drops a wreck once it is off the map, with no blast. Test: a_wreck_falling_off_the_map_is_gone_without_a_blast.
<!-- SECTION:FINAL_SUMMARY:END -->
