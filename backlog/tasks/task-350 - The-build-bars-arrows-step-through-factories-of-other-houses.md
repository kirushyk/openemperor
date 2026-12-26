---
id: TASK-350
title: The build bar's arrows step through factories of other houses
status: Done
assignee: []
created_date: '2026-12-22T19:36:00Z'
updated_date: '2026-12-22T19:46:00Z'
labels: []
dependencies: []
ordinal: 548000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With several houses' factories or MCVs (Atreides and Harkonnen), the original shows next/previous arrows on the build bar.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 It is as GAME.EXE does it, by its rules, data and disassembly
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GAME.EXE's build grid pages in 15s (0x4cda07): NextPage shows while the tab has more than (page+1)*15 entries, PrevPage past the first page, each tab keeps its own page across tab switches (0x4cf592), and a shrunk list steps back (0x4cd9c1). Ours: Game::build_pages per tab, build_page/build_pages_beside, Action::BuildPage, hud::page_arrows under the grid, drawn with the sidebar model's LArrow/RArrow only while shown. Test: a_build_menu_past_its_cells_pages_on_with_its_arrows_each_tab_keeping_its_page.
<!-- SECTION:FINAL_SUMMARY:END -->
