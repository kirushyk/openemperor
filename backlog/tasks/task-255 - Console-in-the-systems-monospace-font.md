---
id: TASK-255
title: Console in the system's monospace font
status: Done
assignee: []
created_date: '2026-12-02T04:17:00Z'
updated_date: '2026-12-02T04:17:00Z'
labels: []
dependencies: []
ordinal: 451000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The console's text is drawn in the system's monospace font, its Tab lists set in columns.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 On macOS the console is drawn in the system's monospace font (SF Mono)
- [x] #2 Where the system gives no font, the console falls back to the built-in fixed-width font
- [x] #3 The names Tab lists line up in columns
- [x] #4 The disc's lettering is drawn as before
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
oe_mono_letters in the macOS shim draws NSFont.monospacedSystemFont's letters ' ' to '~' with CoreText into 32x64 coverage cells (sized so its advance and height fit with room each side), saying the line, cap height, where each letter starts in its cell and its advance. platform::system_mono_letters wraps it (None on Linux and Windows). lettering::monospace packs the cells into picture layers; Letter gains before and advance, so a monospace letter's picture can reach past its advance; the disc's lettering keeps width + spacing. render::pictures appends the font's layers after the disc's, and main now gives pictures with or without the disc, again once the disc is read. Tab lists are padded into columns.
<!-- SECTION:FINAL_SUMMARY:END -->
