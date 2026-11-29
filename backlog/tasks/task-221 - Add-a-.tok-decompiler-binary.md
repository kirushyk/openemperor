---
id: TASK-221
title: Add a .tok decompiler binary
status: Done
assignee: []
created_date: '2026-11-29T01:20:00Z'
updated_date: '2026-11-29T01:26:00Z'
labels: []
dependencies: []
ordinal: 417000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A detok executable that turns the original's mission scripts back into readable source, naming functions and keywords as GAME.EXE does, kinds as Rules.txt lists them and lines of speech by their ids.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 cargo run --bin detok -- ATStart prints the Atreides' first mission as source with names, if blocks indented
- [x] #2 Scripts can be given by name in MISSIONS0001 or as a .tok file path, and --all DIR writes every script
- [x] #3 The token reader is shared with the game, not copied
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Added src/bin/detok.rs. The .tok reader, NAMES, the rules' kind list and the speech numbering moved into src/tok.rs (utf16 into archive.rs), shared by the game and detok. All 228 scripts on the disc decompile.
<!-- SECTION:FINAL_SUMMARY:END -->
