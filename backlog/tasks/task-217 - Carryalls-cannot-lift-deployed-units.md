---
id: TASK-217
title: Carryalls cannot lift deployed units
status: Done
assignee: []
created_date: '2026-11-27T19:45:00Z'
updated_date: '2026-11-27T19:57:00Z'
labels: []
dependencies: []
ordinal: 412000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
An advanced carryall must not pick up a deployed unit such as a deployed Kobra.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A deployed unit cannot be lifted or stolen
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
can_lift and can_steal refuse a deployed unit or one setting up or packing. Test a_carryall_lifts_and_steals_no_deployed_machine.
<!-- SECTION:FINAL_SUMMARY:END -->
