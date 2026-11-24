---
id: TASK-185
title: Big worm shows in mission 1
status: Done
assignee: []
created_date: '2026-11-24T18:50:00Z'
updated_date: '2026-11-24T19:12:00Z'
labels: []
dependencies: []
ordinal: 380000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In ATStart the worm struck at v45 while it lagged by the rocks, so only the unseen small worm fit. The original's SideAIMove sends the side as one AI team (0x44efc0).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A side the script sends somewhere goes as one team, arriving together
- [x] #2 In ATStart the big worm comes up under the enemy group
- [x] #3 A test covers the team's pacing
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
SideAIMove's side now gets spots near the point in team order and is paced to arrive at once (units::arrive_together). Checked on the disc's ATStart: the big worm rises under the group and catches all seven.
<!-- SECTION:FINAL_SUMMARY:END -->
