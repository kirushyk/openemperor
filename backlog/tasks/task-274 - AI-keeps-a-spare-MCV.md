---
id: TASK-274
title: AI keeps a spare MCV
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-04T00:22:00Z'
labels: []
dependencies: []
ordinal: 470000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the AI build an MCV in its factory just in case, or when the one it has is lost.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The AI builds an MCV to keep in reserve, and another when its construction yard or MCV is lost
- [x] #2 A test checks a spare MCV is ordered
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
run_opponents makes an MCV, after the economy's harvesters, carryalls and repair vehicles, whenever an opponent has fewer than OPPONENT_MCVS (2) MCVs, its yard and orders counted: so one to spare, and another once one is lost. Strategy::keep_spares_home keeps undeployed MCVs in the base's middle while the yard stands; once it falls, grow takes the spare and deploys it. Tests: the spare is ordered, and again after the yard goes (game); it waits in the base (strategy).
<!-- SECTION:FINAL_SUMMARY:END -->
