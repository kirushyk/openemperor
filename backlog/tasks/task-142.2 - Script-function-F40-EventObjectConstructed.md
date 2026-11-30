---
id: TASK-142.2
title: Script function F40 EventObjectConstructed
status: Done
assignee: []
created_date: '2026-11-23T15:22:00Z'
updated_date: '2026-11-30T21:42:00Z'
labels: []
dependencies: []
parent_task_id: TASK-142
ordinal: 192000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What the original does (case code at GAME.EXE file offset 0xf2f6c, 0xb5 bytes; +0x400000 in memory): EventObjectConstructed(var, side): TRUE if a kind-6 or kind-9 event's object belongs to `side` (0x4f5b70; in co-op any human partner, 0x4f5ac0); the new object goes into var. Each script keeps a linked list of this update's events at script+0x2c0: records {kind @0, object handle @4, value @8, next @0x1c}. Kind 8 = an object delivered, kinds 6 and 9 = an object constructed (built or placed), kind 11 = an object attacked a side (attacker handle @4, side @8). An Event function's first argument must be an obj variable (0x81 token, slot kind 2, else Script::Error); on a match it stores the event object's handle in that variable and returns TRUE, otherwise FALSE. Used 27 times in 18 of the 228 mission scripts. Argument passing, results and co-op handling are in docs/tok-format.md, 'How the interpreter runs a function'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The game does what the original's EventObjectConstructed does, as described here, in whatever form fits our code (it need not be one function)
- [x] #2 A test runs a script that calls EventObjectConstructed and checks the effect
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Argument order fixed: the scripts write EventObjectConstructed(side, var) and EventObjectTypeConstructed(side, kind, var), the variable last.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Game keeps script_constructed, the ids of units off the line and buildings the player or a computer side puts down since the script last ran (saved; cleared after each run). Battle::constructed(side, kind) gives the first of a side's (counted as SideObjectCount counts) and kind; the interpreter stores it in the call's first variable and answers TRUE. Tests a_thing_finished_is_handed_to_the_script_that_waits_for_its_side_or_kind (mission) and what_comes_off_the_line_is_told_to_the_script_until_it_has_run (game). Walls are not recorded.
<!-- SECTION:FINAL_SUMMARY:END -->
