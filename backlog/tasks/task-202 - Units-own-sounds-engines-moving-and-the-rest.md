---
id: TASK-202
title: 'Units'' own sounds: engines, moving, and the rest'
status: Done
assignee: []
created_date: '2026-11-24T21:11:00Z'
updated_date: '2026-11-24T21:17:00Z'
labels: []
dependencies: []
ordinal: 397000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Units should make all their original sounds, as the Buzzsaw's wroooom
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each unit's moving and other model sounds play as the original's
- [x] #2 The Buzzsaw's saw sound plays
- [x] #3 Tests cover them
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Units on screen and in sight are now heard playing their models' own sound cues as their animations reach them: moving, starting and stopping (the Buzzsaw's BuzzStartMove/BuzzMoving/BuzzStopMove), footsteps, engines, flying, landing, harvesting, buildings' loops. Firing, death and Explode runs stay heard through noises. A destroyed machine with an Explode run now plays it (Combat::ruins) instead of our flying-apart triangles.
<!-- SECTION:FINAL_SUMMARY:END -->
