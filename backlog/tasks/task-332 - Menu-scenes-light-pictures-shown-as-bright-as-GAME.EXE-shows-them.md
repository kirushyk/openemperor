---
id: TASK-332
title: Menu scenes' light pictures shown as bright as GAME.EXE shows them
status: Done
assignee: []
created_date: '2026-12-20T15:01:00Z'
updated_date: '2026-12-20T15:04:00Z'
labels: []
dependencies: []
ordinal: 530000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The main menu's glyphs (%symbol on smalltext/midtext/bigtext, %symbol2 on ^Cylinder01) and the other light pictures of the menu scenes are faint: frontend.rs weights a light picture's color by its alpha when it loads it, and the Metal shader weights it by alpha again (t.rgb * t.a), so it shows at alpha cubed. GAME.EXE weights it once: a 32-bit picture is 0x8888 (0x41c420), flagged see-through (0x41c86a), drawn SRCALPHA/INVSRCALPHA (0x40ee20).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A menu scene's light picture is weighted by its alpha once, by the backend, not again when it is loaded
- [x] #2 The title screen's glyphs show as bright as their pictures over alpha once
- [x] #3 All tests pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Dropped frontend.rs's weighting of a light picture's texels by alpha at load: the Metal shader already weighs each texel by its alpha (t.rgb * t.a), so menu scenes' light pictures showed at alpha cubed. Now once, as GAME.EXE blends a 32-bit picture (0x41c420, 0x41c86a, 0x40ee20). The main menu's glyph cylinder (%symbol2), glyph rows (%symbol), glows and horizons now show; confirmed by the user.
<!-- SECTION:FINAL_SUMMARY:END -->
