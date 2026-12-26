---
id: TASK-378
title: Read every figure of the rules from the disc's own files
status: Done
assignee: []
created_date: '2026-12-26T22:14:00Z'
updated_date: '2026-12-26T23:21:00Z'
labels: []
dependencies: []
ordinal: 576000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The figures copied by hand out of Rules.txt (and what else was copied from the original's text files) are read from the player's disc as the game starts instead, so that nothing of them is written in the code.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Rules.txt is parsed as GAME.EXE reads it, veterancy levels, repeated keys and commented-out sections included
- [x] #2 Units', buildings', weapons', warheads' and general figures come from the file read; no copied table of them is left in src
- [x] #3 The figures read match the ones the code had, each difference explained by the file
- [x] #4 The whole test suite passes, and every mission runs from start to end
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
src/rules.rs reads Rules.txt and ArtIni.txt off the disc before anything else is asked for; units, buildings, guns, bullets, warheads, veterancy, menus, the starport, reinforcements, worms and the original opponent's categories come from the first, models, build buttons, flashes, shots, hits and the sides' colours from the second (src/render/art.rs). Every figure was dumped before and after and each difference found in the file. Suite: 1218 pass; render::original::scratch_measure::measure, a scratch test with a disc's path in it, failed before too. All 156 missions run to an end with both opponents; Atreides Heighliner, Save The Duke, Ordos Heighliner, ORP1D13OR and ORP3D10TL are not won by --try-missions, nor were they before, and ORP1D15SA and the Atreides' Ordos homeworld assault go either way by the seed, as before. Saves of version 5 no longer load. Own guesses the rules have a figure for: TASK-379.
<!-- SECTION:FINAL_SUMMARY:END -->
