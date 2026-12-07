---
id: TASK-323
title: Halo laid on the model's ^ part, a circle seen in perspective; no black square
status: Done
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-07T23:08:00Z'
labels: []
dependencies: []
ordinal: 519000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the halo ring looks like a tilted oval, not a circle in perspective, and now shows a black square. GAME.EXE lays it on the model's #^^ part (0x530b30 with '^'), a 106.7-wide square; !Halo is a 24-bit TGA that GAME.EXE gives a quarter-brightness alpha.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The halo is a circle on the ground the size of the model's ^ part, with no black square
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The halo is sized by the model's #^^0 part (found like GAME.EXE's 0x530b30 search for '^', posed and transformed), a square scaled evenly, so the ring is a circle seen in perspective; models without one keep their footprint. The 24-bit !Halo picture gets alpha from its brightest channel >> 2 as GAME.EXE's loader gives unmarked-alpha TGAs, so no black square. Tests cover the Devastator's square and the ring's alpha.
<!-- SECTION:FINAL_SUMMARY:END -->
