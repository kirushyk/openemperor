---
id: TASK-272
title: AI holds the ways up onto its rock upland with battle vehicles
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-04T00:17:00Z'
labels: []
dependencies: []
ordinal: 468000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the AI defend the entries to its rock upland, the slopes, by putting battle vehicles at the edge.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The AI finds the slopes leading onto its upland and posts combat vehicles at their tops
- [x] #2 A test checks vehicles are posted at a slope's top
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
strategy::ways_up floods the drivable rock (Rock, NbRock) from an owner's buildings out to GUARD_REACH and returns, for each stretch of its edge that drops onto lower drivable ground, the edge square nearest the stretch's middle. Strategy::hold_ways_up posts up to half of the home vehicles there, two (HOLD_EACH) at each way, the ways nearest the rally point first; they still chase intruders, and are left out of the rally and the waves. Test: a cliff-walled plateau with one gap.
<!-- SECTION:FINAL_SUMMARY:END -->
