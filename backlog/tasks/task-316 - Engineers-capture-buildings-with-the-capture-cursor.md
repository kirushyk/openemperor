---
id: TASK-316
title: Engineers capture buildings, with the capture cursor
status: Done
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-08T00:15:00Z'
labels: []
dependencies: []
ordinal: 512000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: engineers in the Ordos Highliner (heighliner) mission could not capture the plant. Implement capture as GAME.EXE does, with its own cursor.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An engineer sent at a capturable building takes it over as GAME.EXE does, and the cursor over one shows the original's capture cursor
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Engineers take over only what the rules mark CanBeEngineered (new CAN_BE_ENGINEERED table; towers, frigates, HK/Ordos barracks are not). As GAME.EXE's engineer does (0x568b45), one that reaches the building goes into it and is gone, the building its side's (units::enter_buildings, after board_apcs). Reach is measured to the building's solid squares, not its middle, so big ones such as the Highliner's 8x7 oxygen plant can be entered; the engineer heads for the nearest side, to which a route can be found. Ground units now always route round standing buildings and props: the plain terrain route ran through the Highliner's barrel rows and the unit flipped between the two routes for ever. Cursor over a capturable building with an engineer selected is the original's ENTER cursor (CursorLook::Capture). Tests: rules table, entering a big building from its side, game-level capture with cursor and engineer gone; full suite passes but the known faction_screen_and_message_box_fit.
<!-- SECTION:FINAL_SUMMARY:END -->
