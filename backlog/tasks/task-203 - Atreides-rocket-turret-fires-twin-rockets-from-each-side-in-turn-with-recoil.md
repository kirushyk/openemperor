---
id: TASK-203
title: Atreides rocket turret fires twin rockets from each side in turn, with recoil
status: Done
assignee: []
created_date: '2026-11-24T21:15:00Z'
updated_date: '2026-11-24T21:23:00Z'
labels: []
dependencies: []
ordinal: 398000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Its tubes should recoil as it fires; it fires only from the right; it should fire a twin from one side, soon a twin from the other, then cool down
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Two rockets leave one side, then two the other, then it reloads
- [x] #2 Its fire animation plays (tubes go back)
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Atreides rocket turret now fires two rockets together from one side's upper and lower tubes (>>0, >>2), then 10 updates later two from the other side (>>1, >>3), then reloads the rest of its ReloadCount of 45 updates. Its model's Fire 0 run plays as it fires, its tubes kicking back, with both its launch sounds heard once.
<!-- SECTION:FINAL_SUMMARY:END -->
