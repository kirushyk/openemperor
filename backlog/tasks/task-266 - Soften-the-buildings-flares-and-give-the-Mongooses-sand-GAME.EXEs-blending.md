---
id: TASK-266
title: Soften the buildings' flares and give the Mongoose's sand GAME.EXE's blending
status: Done
assignee: []
created_date: '2026-12-03T05:48:00Z'
updated_date: '2026-12-03T05:48:00Z'
labels: []
dependencies: []
ordinal: 462000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the Mongoose's step dust was too opaque or wrongly added, and the Ordos buildings gave off parts too opaque. Also check whether GAME.EXE turns its particles.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Only a building's % picture with no alpha is excepted, and it is added only as much as its made alpha
- [x] #2 The Mongoose's sand is seen through by the alpha GAME.EXE makes it
- [x] #3 Whether GAME.EXE turns particles is checked and written down
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Particles carry a Blend: Added, Glowing (added by the made alpha, GLOW level) for a building's % flare with no alpha, SeenThrough otherwise. Mongoose and sonic-shot sand are back to GAME.EXE's blending. GAME.EXE does not turn particles: its point lists keep position, half size, colour and frame rectangle only (0x4b1764, 0x4b30ff). Notes fixed: state 0xf is alpha testing, not depth writing.
<!-- SECTION:FINAL_SUMMARY:END -->
