---
id: TASK-326
title: >-
  Every building goes up by the original's construction model, with its welding
  sparks
status: Done
assignee: []
created_date: '2026-12-13T04:54:00Z'
updated_date: '2026-12-13T04:57:00Z'
labels: []
dependencies: []
ordinal: 522000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With the disc, some things going up still show our own cranes and scaffolding, and none shows the original's welding. GAME.EXE draws each building's _HC model playing Construct; a joined piece of wall with no _HC model of its own takes the plain wall's (0x4fa928). The welding is the _HC models' own particle systems, !D1light sparks started and stopped on their #part nodes, which we read but hold back while anything is going up.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 With the disc, every building, tower and piece of wall a player can put up plays the original's construction model, none our scaffolding
- [x] #2 The particle systems of a construction model run while it plays, so a building is welded where and when the original's is, and an MCV's yard too
- [x] #3 Once a building is up, nothing of its construction model's particle systems goes on, and its own start afresh
- [x] #4 Tests cover all three
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
All buildable buildings and towers have an _HC model with a Construct run on the disc; only joined walls lacked one and got our cranes and scaffolding. GAME.EXE falls back to the plain wall's (0x4fa928). Welding was read but run_particles_of skipped whatever was under construction. The disc has no welding on some buildings (listed in docs/game-exe.md), and those have none here either. Checked by tests reading the disc, not by eye in the running game.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
With the disc, everything put up, walls joined anyhow too, plays the original's construction model; its particle systems run meanwhile, so buildings and an MCV's yard are welded with the original's sparks, and the MCV's home-made drill sparks and dust are left out. A building's own systems start afresh once it is up. Our scaffolding and sparks remain only without the disc.
<!-- SECTION:FINAL_SUMMARY:END -->
