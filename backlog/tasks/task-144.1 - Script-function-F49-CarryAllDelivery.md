---
id: TASK-144.1
title: Script function F49 CarryAllDelivery
status: Done
assignee: []
created_date: '2026-11-23T15:22:00Z'
updated_date: '2026-11-30T21:48:00Z'
labels: []
dependencies: []
parent_task_id: TASK-144
ordinal: 198000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What the original does (case code at GAME.EXE file offset 0xf0f38, 0x59 bytes; +0x400000 in memory): CarryAllDelivery(side, kind, pos): returns an obj. Looks up the kind named "Carryall" (0x5974c0) and has the world fly one in (0x594580(pos, kind, carryall kind, side, 1)) carrying a new `kind` for `side` to pos; the result is the delivered object's handle.  Used 45 times in 11 of the 228 mission scripts. Argument passing, results and co-op handling are in docs/tok-format.md, 'How the interpreter runs a function'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The game does what the original's CarryAllDelivery does, as described here, in whatever form fits our code (it need not be one function)
- [x] #2 A test runs a script that calls CarryAllDelivery and checks the effect
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
CarryAllDelivery(side, kind, pos): units::deliver_by_carryall (the harvester delivery made general) has a carryall fly in from past the nearest edge with a new unit of that kind for the side, put it down as near pos as there is room and fly off; the unit joins the side, is noted as delivered for EventObjectDelivered, and is the call's result. Only units go (vehicles, infantry). Tests a_script_has_a_carryall_bring_a_thing_and_keeps_it, a_carryall_brings_any_unit_a_script_asks_for_to_where_it_says_and_leaves.
<!-- SECTION:FINAL_SUMMARY:END -->
