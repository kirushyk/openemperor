---
id: TASK-262
title: >-
  Read the models' sounds, new pictures and slides at the frames GAME.EXE's
  table gives them
status: To Do
assignee: []
created_date: '2026-12-03T00:31:00Z'
labels: []
dependencies: []
ordinal: 458000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
xbf::timed finds what a model's animation sets off at each frame by a guess at its table, which puts each effect past the first frame one frame later than GAME.EXE reads it (0x5447c0, 0x46edc0: a count of tracks; each its number of frames, a name's length, how many effects each frame from 0 sets off, the name, then the effects in turn). The particle systems' emissions are already read exactly (xbf::emissions); the sounds (kind 9), new pictures (kind 6) and slides (kind 7) should be read the same way, and any timing tuned to the guess checked again (the infantry's Crush in Run Over).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The sounds, new pictures and slides of a model's animation are each at the frame GAME.EXE's table gives it
- [ ] #2 Tests cover it
<!-- AC:END -->
