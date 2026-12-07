---
id: TASK-294
title: Work out the rules' AI threats once, not on every hunt
status: Done
assignee: []
created_date: '2026-12-07T00:01:00Z'
updated_date: '2026-12-07T00:07:00Z'
labels: []
dependencies: []
ordinal: 490000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Role::ai_threat parsed every AI_THREATS name through Role::named, formatting rules names, on each call; go_hunting calls it for every unit every update, so a large Ordos battle crawled (seconds per update headless).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ai_threat reads a table made once
- [x] #2 Its values are unchanged (tests)
- [x] #3 --try-missions ordos runs through
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::ai_threat keeps the rules' threats, resolved to roles, in a OnceLock table. --try-missions ordos now runs all 52 battles in 84 s (all won) where it had crawled for over 10 minutes; Harkonnen 51/51 and Atreides 53/53 still.
<!-- SECTION:FINAL_SUMMARY:END -->
