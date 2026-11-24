---
id: TASK-187
title: Buildings explode with the original's animations
status: Done
assignee: []
created_date: '2026-11-24T18:50:00Z'
updated_date: '2026-11-24T20:12:00Z'
labels: []
dependencies: []
ordinal: 382000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Destroyed buildings play the original's explosion and leave some infantry behind; a defeated side's buildings blow up too
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A destroyed building plays its rules' explosion
- [x] #2 Some infantry come out as the rules say
- [x] #3 A defeated side's remaining buildings explode
- [x] #4 Tests cover them
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A destroyed building or tower now falls apart as its destroyed (_h3) model plays its Explode run once (Combat::ruins, original::draw_ruin), with its explosion. Faces painted with holes are kept however little shows, so the ruins' burnt girders draw. Out come its rules' NumInfantryWhenGone of its house's light infantry (GAME.EXE names no type in the rules; assumed). When a side is beaten, what it has left (windtraps, walls) goes up too, with no one coming out.
<!-- SECTION:FINAL_SUMMARY:END -->
