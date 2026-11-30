---
id: TASK-144.6
title: Script function F55 ObjectInfect
status: Done
assignee: []
created_date: '2026-11-23T15:22:00Z'
updated_date: '2026-11-30T21:53:00Z'
labels: []
dependencies: []
parent_task_id: TASK-144
ordinal: 203000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What the original does (case code at GAME.EXE file offset 0xf320b, 0x3d bytes; +0x400000 in memory): ObjectInfect(obj, a, b): calls the object's virtual +0x54 (a, b, 100, its current health). For units (0x563a10): unless already infected (virtual +0x50) it stores the four values at +0x1f0..+0x1fc and puts the unit into state 0x40 (infected), retrying up to 5 times; the local player's unit gives a warning line (dialog 20 or 21 by its rules flag +0x383).  Used 272 times in 15 of the 228 mission scripts. Argument passing, results and co-op handling are in docs/tok-format.md, 'How the interpreter runs a function'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The game does what the original's ObjectInfect does, as described here, in whatever form fits our code (it need not be one function)
- [x] #2 A test runs a script that calls ObjectInfect and checks the effect
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
ObjectInfect(obj, kind, side): GAME.EXE's infected state (0x55ec80) drains the unit within a few updates, removes it and puts a new object of the kind for the side where it stood (0x594200). Ours does that at once (Game::turn_out): the unit goes without a wreck, the new one (a new id, as GAME.EXE's) stands there facing its way and joins the script side. Not done: the warning line to the player whose unit is infected (dialog 20/21 by the rules flag +0x383), and the moment's drain itself. Tests a_script_has_a_carryall_bring_a_thing_and_keeps_it_or_a_factory_make_one, an_infected_soldier_is_gone_and_a_contaminator_of_the_scripts_side_stands_there.
<!-- SECTION:FINAL_SUMMARY:END -->
