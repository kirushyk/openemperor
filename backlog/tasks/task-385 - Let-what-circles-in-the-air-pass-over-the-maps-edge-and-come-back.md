---
id: TASK-385
title: Let what circles in the air pass over the map's edge and come back
status: Done
assignee: []
created_date: '2026-12-27T10:21:00Z'
updated_date: '2026-12-27T22:32:00Z'
labels: []
dependencies: []
ordinal: 583000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Air drones and the like sent near the map's edge press against it, slide along it and crumple together, as fly_on keeps them on the map. The user asks to let them fly past the edge and return.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A drone circling a spot by the edge or in a corner flies its whole circle, past the edge and back
- [x] #2 Several sent there do not bunch up on the edge
- [x] #3 It is never far off the map
- [x] #4 All tests pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
What circles flies its whole circle past the map's edge and back; the test sends several to edges and corners.
<!-- SECTION:FINAL_SUMMARY:END -->
