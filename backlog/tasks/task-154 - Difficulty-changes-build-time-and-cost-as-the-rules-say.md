---
id: TASK-154
title: Difficulty changes build time and cost as the rules say
status: Done
assignee: []
created_date: '2026-11-23T14:32:00Z'
updated_date: '2026-11-29T23:01:00Z'
labels: []
dependencies: []
ordinal: 154000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rules give each kind EasyBuildTime/NormalBuildTime/HardBuildTime (file 0x21b9c4, 0x21ba8c, 0x21bb54) and EasyBuildCost/NormalBuildCost/HardBuildCost (0x21bc1c, 0x21bce4, 0x21bdac), percentages for the computer's sides. The AI's own difficulty is ai_difficulty.ini (file 0x1e63a8, read at 0x31aaf; 'expecting level from 1 to 9', 0x1e6338). Our skirmish difficulty radios set nothing of these. Offsets are into GAME.EXE as Game1.cab holds it (2 449 408 bytes); add 0x400000 for the address in memory. The map is docs/game-exe.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The computer's sides build at the time and cost the chosen difficulty's rules give
- [x] #2 A test checks a kind's time and cost at each difficulty
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
units::BuildTerms (time and cost shares) from the rules' Easy/Normal/HardBuildTime and BuildCost, which GAME.EXE reads as a pair, human then computer (0x529a90), and takes by a side's difficulty at side+0x898 (0x53c8b0, 0x53c930). BuildTerms::for_computer gives a computer side the other end from the player's pick, as the rules' comments have it. Strategy::terms, Game::build_terms; work_and_pay, paid_for, still_owed, work_on_making and the opponents' spending take them. The player keeps normal.
<!-- SECTION:FINAL_SUMMARY:END -->
