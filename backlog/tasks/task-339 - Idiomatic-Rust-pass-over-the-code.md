---
id: TASK-339
title: Idiomatic Rust pass over the code
status: Done
assignee: []
created_date: '2026-12-21T06:03:00Z'
updated_date: '2026-12-21T06:46:00Z'
labels: []
dependencies: []
ordinal: 537000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Revisit the code for what is not idiomatic Rust, what can be said in fewer lines, what is duplicated, and what sits at the wrong level, and rewrite it without changing what it does.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Clippy's warnings (default and selected pedantic/style lints) are fixed where the fix is idiomatic
- [x] #2 Duplicated functionality found is shared
- [x] #3 Functionality in the wrong place is moved where CLAUDE.md puts it
- [x] #4 All tests pass, cargo fmt clean, behaviour unchanged
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Clippy: its default warnings fixed, plus a chosen set of pedantic ones whose fixes cannot change behaviour (let-else, ?, then_some, contains_key, for loops over for_each, if-expressions, inline format args, method references, unneeded borrows). Left on purpose: or_fun_call (it would change when random draws happen), option_if_let_else, NaN-aware !(x <= y) in xbf.rs, index loops that touch two rows. Renamed from_* methods that take self (world_at_across_and_down, highest_level_set). De-duplicated: the house-own table lookup behind Role::ai_threat/explosion/debris (houses_own, named); the little-endian u32 reader (archive::u32_at, now used by battlefield, music, discs); vector math written out in five places (new vector.rs: sub, dot, cross, unit_vector); the script interface's 'living thing of this id' lookup (Game::living, living_mut). Moved: about 1000 lines of menu layout (buttons, sliders, lists, panels, the new-units and load/save screens) out of game.rs into a new menu.rs beside hud.rs. player_start stayed in game.rs, which also mended a split doc comment. Fixed a flaky multiplayer test helper: play_turns waited for both copies' clocks to be equal at the moment it looked, which never happens when they alternate a step apart; it now levels the copy that is behind (0 failures in 40 runs, before about 1 in 8).
<!-- SECTION:FINAL_SUMMARY:END -->
