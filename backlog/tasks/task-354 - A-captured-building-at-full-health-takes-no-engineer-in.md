---
id: TASK-354
title: A captured building at full health takes no engineer in
status: In Progress
assignee: []
created_date: '2026-12-22T19:36:00Z'
updated_date: '2026-12-22T20:23:00Z'
labels: []
dependencies: []
ordinal: 552000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Engineers sent into an own, fully healthy captured building are used up for nothing.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 It is as GAME.EXE does it, by its rules, data and disassembly
- [ ] #2 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Checked: an engineer is never sent into, nor goes into, a building of its own side at full health (can_mend wants it hurt), and a second engineer sent at a building the first takes whole stops and stays (test engineers_sent_at_a_building_the_first_takes_whole_stop_and_stay). GAME.EXE's arrival (0x568b45) checks only the owner. Waiting on the exact case from the user.
<!-- SECTION:NOTES:END -->
