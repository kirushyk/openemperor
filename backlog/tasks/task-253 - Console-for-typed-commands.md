---
id: TASK-253
title: Console for typed commands
status: Done
assignee: []
created_date: '2026-12-02T03:43:00Z'
updated_date: '2026-12-02T03:48:00Z'
labels: []
dependencies: []
ordinal: 449000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A console that ~ opens and closes over the upper part of the screen, semi-transparent, where commands are typed: exit quits the game, add NAME [SIDE] puts a unit or building of that rules name where the next click on the map lands.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ~ (or `) opens the console and closes it again
- [x] #2 Typed characters show on its line, Backspace takes the last one off, Enter runs it
- [x] #3 It covers the upper part of the screen, semi-transparent
- [x] #4 exit quits the game
- [x] #5 add NAME [SIDE] puts a unit or building of that name where the map is clicked, until called off
- [x] #6 Keys typed into it do not reach the game
- [x] #7 Tab completes a command, or after add a name, and lists what fits when it cannot go further
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A console toggled by ~ or ` over the screen's upper half on a see-through dark backing (render.rs, laid out in hud.rs). It takes every key while open, number keys too; Backspace edits, Enter runs, Escape closes. Commands: exit quits the game; help lists them; add NAME [SIDE] readies a new ClickMode::Put that puts that kind (any rules name, any case, a ConYard dug in) at each click on the map for that side until right click or Escape. Tab completes the command or the name (units::rules_names, every name Role::named knows) or lists those that fit.
<!-- SECTION:FINAL_SUMMARY:END -->
