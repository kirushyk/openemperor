---
id: TASK-238
title: Aircraft rearm at the rules' RearmRate
status: Done
assignee: []
created_date: '2026-11-30T21:25:00Z'
updated_date: '2026-11-30T21:26:00Z'
labels: []
dependencies: []
ordinal: 434000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE (0x442f7b) gives each weapon of an aircraft on its landing pad one shot back every RearmRate (50) updates; ours loaded one every 1.2 s.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A landed aircraft gets one shot back every 50 updates
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
RELOAD_SECONDS is the rules' RearmRate, 50 updates (2 s), as 0x442f7b rearms each weapon on a pad; it was 1.2 s.
<!-- SECTION:FINAL_SUMMARY:END -->
