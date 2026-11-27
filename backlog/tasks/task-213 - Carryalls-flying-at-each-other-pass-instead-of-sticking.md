---
id: TASK-213
title: Carryalls flying at each other pass instead of sticking
status: Done
assignee: []
created_date: '2026-11-27T19:45:00Z'
updated_date: '2026-11-27T19:57:00Z'
labels: []
dependencies: []
ordinal: 408000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two free carryalls meeting nose to nose stop dead, or both slide along the map edge together: fly_on had no steering round other fliers, only the overlap push.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Circling fliers bear off to their right for others just ahead, and two meeting head on pass
- [x] #2 A test flies two carryalls at each other and both get past
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
fly_on had no steering round other fliers; head-on carryalls pushed each other to a standstill or slid along the edge together. units::dodge_fliers bears a circling flier up to a quarter turn right for fliers within twice their joint reach ahead; both bear right and pass. Test two_carryalls_flying_at_each_other_pass_and_get_where_they_were_sent.
<!-- SECTION:FINAL_SUMMARY:END -->
