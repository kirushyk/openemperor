---
id: TASK-288
title: 'Console commands: info, money, reveal, win/lose, tech, veteran, movie'
status: Done
assignee: []
created_date: '2026-12-06T12:42:00Z'
updated_date: '2026-12-06T12:42:00Z'
labels: []
dependencies: []
ordinal: 484000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Debug and investigation commands for the console, to check tech gates, veteran ranks and the campaign's movies.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 info tells the selected units' rules section, side, health, rank, weapon and place
- [x] #2 money [CREDITS [SIDE]] says or gives a side's credits
- [x] #3 reveal lifts the fog of war
- [x] #4 win and lose end a battle not yet over
- [x] #5 tech [LEVEL] says or sets the campaign's tech level
- [x] #6 veteran RANK puts the selected units at rank 0 to 3, keeping their share of health
- [x] #7 movie NAME plays one of Movies.txt's movies and goes back after; movies lists them; Tab completes them
- [x] #8 help lists the new commands; tests cover each
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Added the seven commands to Game::run_command, with Unit::set_rank in units.rs and campaign::movie_files; a console movie returns to the screen it was asked from via Game::interlude_back. Tests: the_console_* in game.rs.
<!-- SECTION:FINAL_SUMMARY:END -->
