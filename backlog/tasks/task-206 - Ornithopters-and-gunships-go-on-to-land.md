---
id: TASK-206
title: Ornithopters and gunships go on to land
status: Done
assignee: []
created_date: '2026-11-24T22:24:00Z'
updated_date: '2026-11-24T22:54:00Z'
labels: []
dependencies: []
ordinal: 401000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Aircraft sent back should go on to land at their pad, as the original
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Sent home, an Ornithopter or a gunship lands at its pad
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
An idle Ornithopter or gunship with no enemy by it now always goes on to land on a free pad of its owner's, however far, after being sent somewhere or home (before, only within 452 units, and one sent somewhere sat down there: this undoes that earlier decision of 611fc52). Landers look for enemies before choosing a pad, so a loaded one by an enemy fights first.
<!-- SECTION:FINAL_SUMMARY:END -->
