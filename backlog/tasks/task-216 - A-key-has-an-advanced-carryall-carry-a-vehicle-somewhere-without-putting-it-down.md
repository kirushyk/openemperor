---
id: TASK-216
title: >-
  A key has an advanced carryall carry a vehicle somewhere without putting it
  down
status: Done
assignee: []
created_date: '2026-11-27T19:45:00Z'
updated_date: '2026-11-27T19:57:00Z'
labels: []
dependencies: []
ordinal: 411000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With a key held, sending an advanced carryall holding a vehicle moves it there and keeps holding it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Held key: the carryall flies there and does not put the vehicle down
- [x] #2 Without the key it puts it down as now
- [x] #3 A test covers both
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Control held while sending carrying carryalls on the ground calls units::keep_hold, which clears their unloading: they fly there and keep the vehicle. Without Control they put it down as before. Test a_carryall_told_to_keep_hold_flies_its_load_there_without_putting_it_down; the existing put-down test still holds.
<!-- SECTION:FINAL_SUMMARY:END -->
