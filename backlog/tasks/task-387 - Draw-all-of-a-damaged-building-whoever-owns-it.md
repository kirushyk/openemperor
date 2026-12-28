---
id: TASK-387
title: Draw all of a damaged building, whoever owns it
status: Done
assignee: []
created_date: '2026-12-27T10:27:00Z'
updated_date: '2026-12-27T22:32:00Z'
labels: []
dependencies: []
ordinal: 585000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In The Last Battle a damaged Ix building looks as if some of its triangles were missing till the player captures it; then it looks whole. Find what differs in how it is drawn before and after.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is found and named
- [x] #2 A damaged building of any side is drawn whole, captured or not
- [x] #3 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
We left out faces by their normals, and the damaged model's are wrong ways round; GAME.EXE culls by the order of the corners (D3DCULL_CCW, 0x417d80). Now ours does. Seen on screen; test in render/original.rs.
<!-- SECTION:FINAL_SUMMARY:END -->
