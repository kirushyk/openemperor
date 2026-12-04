---
id: TASK-273
title: AI gathers air forces and raids with them
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-04T00:19:00Z'
labels: []
dependencies: []
ordinal: 469000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the AI accumulate aerial forces and make raids.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The AI builds up a force of aircraft before sending them, together, against a target
- [x] #2 A test checks aircraft wait for a raid's size and then go together
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Strategy::think counts aircraft gathered at the rally point apart from the ground army: once RAID_SIZE (4) are there they set off together as attackers, pressing on like a wave, while the ground wave waits for its own size. Test: three ornis wait, the fourth sends all four and no ground wave.
<!-- SECTION:FINAL_SUMMARY:END -->
