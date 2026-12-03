---
id: TASK-267
title: >-
  Keep a held particle single when its system is stopped and started again in
  one update
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-03T23:32:00Z'
labels: []
dependencies: []
ordinal: 463000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: a stationary Buzzsaw's single flash looks accumulated. Its lights are held on their part and stopped and started again two frames on; an update passing both kept the old flash beside the new.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A stop takes away the particles held on its part at once, as GAME.EXE does (0x4b1de0)
- [x] #2 A test stopping and starting a held light every update keeps one particle
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
run_particles_of removes a stopped system's held motes as the stop cue is applied, not after all cues, so a start in the same update holds only its own. GAME.EXE also ignores a start of a system already going on that part (0x4b1cc0), as ours already did.
<!-- SECTION:FINAL_SUMMARY:END -->
