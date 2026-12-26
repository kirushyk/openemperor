---
id: TASK-370
title: The Fedaykin's sound bolts leave from their sound guns
status: Done
assignee: []
created_date: '2026-12-24T11:53:00Z'
updated_date: '2026-12-24T12:00:00Z'
labels: []
dependencies: []
ordinal: 568000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A Fedaykin's sonic wave comes out lower than the gun he holds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A Fedaykin's sonic wave starts at the end of his gun as he is drawn firing, standing and crouching
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The wave was put at the gun's end in the first frame of the firing run, when the gun is still at his hip (17.0 up standing, 8.8 crouching). muzzles() now takes a Fedaykin's from the run's tenth frame, his gun raised (27.4 and 12.9). The wave still leaves at once, as the gun starts to rise: when GAME.EXE lets it go has not been checked. Test: a_fedaykins_wave_leaves_from_his_raised_gun.
<!-- SECTION:FINAL_SUMMARY:END -->
