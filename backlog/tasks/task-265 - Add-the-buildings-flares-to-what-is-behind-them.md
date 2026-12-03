---
id: TASK-265
title: Add the buildings' flares to what is behind them
status: Done
assignee: []
created_date: '2026-12-03T03:34:00Z'
updated_date: '2026-12-03T03:34:00Z'
labels: []
dependencies: []
ordinal: 461000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The user asked for additive blending for the flares on buildings: the @!%Engine particles, which GAME.EXE lays over by a faint made alpha.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A particle whose picture is marked % and @ and keeps no alpha is added
- [x] #2 Particles whose pictures keep their own alpha stay seen through
- [x] #3 A disc test checks the Ordos factory's flares are added
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
read_particles adds a system whose picture is light of its own (%) with no alpha in its file: the @!%Engine flares on Ordos buildings, smelters and the Ordos hangar, and the !%09@sand of the sonic shot and Mongoose. Noted as a deliberate difference in docs/not-implemented.md.
<!-- SECTION:FINAL_SUMMARY:END -->
