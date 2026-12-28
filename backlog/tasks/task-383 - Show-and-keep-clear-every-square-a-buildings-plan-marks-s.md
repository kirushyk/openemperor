---
id: TASK-383
title: Show and keep clear every square a building's plan marks s
status: Done
assignee: []
created_date: '2026-12-27T10:11:00Z'
updated_date: '2026-12-27T22:32:00Z'
labels: []
dependencies: []
ordinal: 581000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Placing a starport shows notches in its green squares: its Occupy rows mark s beside its front, within its plot, and plan_squares takes s only from the rows before the plot. GAME.EXE checks every b, d, p and s square (0x595f60).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A starport's plan has the s squares beside its front
- [x] #2 Every building's plan is all its Occupy squares but n
- [x] #3 Seen on screen for a starport and a palace
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A building's plan is every square of its Occupy rows but n, s among them, shown and checked as it is placed. Tests in units.rs; seen on screen for a starport and a palace.
<!-- SECTION:FINAL_SUMMARY:END -->
