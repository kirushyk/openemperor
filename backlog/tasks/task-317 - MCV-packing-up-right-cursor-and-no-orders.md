---
id: TASK-317
title: 'MCV packing up: right cursor and no orders'
status: Done
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-08T04:05:00Z'
labels: []
dependencies: []
ordinal: 513000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: while an MCV is packing up (undeploying), the cursor switches and lets orders change things; it should show the proper cursor and allow nothing.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 While a yard packs up the cursor is the original's and no order changes what it does
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
While all that is selected is a yard putting itself together or folding up (Unit::yard_is_changing), the cursor over the map is the original's CU_Cant_Move_H0 (CursorLook::CantMove) and a click there orders nothing; it offers no deploy cursor on itself either. Picking other units still works. Test: a_yard_folding_up_takes_no_orders_under_the_cant_move_cursor.
<!-- SECTION:FINAL_SUMMARY:END -->
