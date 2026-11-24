---
id: TASK-186
title: Smooth normals on organic models
status: Done
assignee: []
created_date: '2026-11-24T18:50:00Z'
updated_date: '2026-11-24T19:16:00Z'
labels: []
dependencies: []
ordinal: 381000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Worm and Tleilaxu buildings look faceted; check how GAME.EXE lights XBF vertices
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Lighting uses normals as the original does, so shared vertices shade smoothly
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The disc's normals were already smooth; parts that bend (worm bodies, the flesh vat's maggot and slobba) were drawn with flat per-face normals. They now take, each frame, the mean of the faces' ways at each shared vertex, as the original's mesh code does (0x424b55).
<!-- SECTION:FINAL_SUMMARY:END -->
