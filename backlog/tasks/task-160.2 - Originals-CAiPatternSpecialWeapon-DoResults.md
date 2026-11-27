---
id: TASK-160.2
title: Original's CAiPatternSpecialWeapon::DoResults
status: Done
assignee: []
created_date: '2026-11-23T15:23:00Z'
updated_date: '2026-11-27T04:49:00Z'
labels: []
dependencies: []
parent_task_id: TASK-160
ordinal: 324000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original's C++ CAiPatternSpecialWeapon::DoResults, in GAME.EXE at file offset 0x40020, 0x27c bytes (+0x400000 in memory; the size runs to the next known function start). What it does: When the superweapon is charged, picks a target square from what it knows of the enemy and fires at it ('Special Weapon charged - firing!'; 'No target in tile!'). Its name comes from the executable's own messages; docs/game-exe.md maps the subsystem.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The game has what CAiPatternSpecialWeapon::DoResults does in the original, in whatever form fits our code: it need not be one function, nor be built the same way
- [x] #2 A test covers that behaviour
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Each side's superweapon charges in Game::recharges; an opponent whose AI runs fires once charged at the enemy thing round which what its weapon would strike costs the most within its reach (Game::superweapon_target), and waits while there is nothing. Our reading of 'picks a target square from what it knows': it sees everything. Test: the_player_hears_their_superweapon_launch_and_an_enemys_coming.
<!-- SECTION:FINAL_SUMMARY:END -->
