---
id: TASK-149.3
title: Script function F82 ForceWormStrike
status: Done
assignee: []
created_date: '2026-11-23T15:22:00Z'
updated_date: '2026-11-23T22:42:00Z'
labels: []
dependencies: []
parent_task_id: TASK-149
ordinal: 224000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What the original does (case code at GAME.EXE file offset 0xf2c02, 0x1f bytes; +0x400000 in memory): ForceWormStrike(pos): the game's worm manager (0x44a800) makes a worm strike at pos now (0x4e3220 -> 0x46dbc0).  Used 8 times in 5 of the 228 mission scripts. Argument passing, results and co-op handling are in docs/tok-format.md, 'How the interpreter runs a function'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The game does what the original's ForceWormStrike does, as described here, in whatever form fits our code (it need not be one function)
- [x] #2 A test runs a script that calls ForceWormStrike and checks the effect
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
8eaed48 has a stand-in Battle::worm_strike. It picks BigWorm or SmallWorm, whichever fits on sand, and kills ground units within Size*16 world units (0x46d420, 0x46cf40). There is no worm model, wormsign or sound. Session openemperor-79 is building the real worms on top of it.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
ForceWormStrike now goes through units::Worms::strike, with the big worm seen and heard; tests in units and game.
<!-- SECTION:FINAL_SUMMARY:END -->
