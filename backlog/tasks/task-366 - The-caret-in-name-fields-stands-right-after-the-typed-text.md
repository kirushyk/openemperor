---
id: TASK-366
title: The caret in name fields stands right after the typed text
status: Done
assignee: []
created_date: '2026-12-24T11:52:00Z'
updated_date: '2026-12-24T11:53:00Z'
labels: []
dependencies: []
ordinal: 564000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On the save screen the caret is placed by the built-in pixel font's width, though the text is drawn in the original's narrower lettering, so it runs too far right. The lobby's and game setup's name fields do the same.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The caret stands right after the last letter drawn on the save screen
- [x] #2 The same holds for the player's name in the lobby and the game setup
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The carets on the save screen, in the lobby and in the game setup are placed with drawn_width, which measures the lettering the text is drawn in, instead of the built-in font's width. Checked by reading the code and running the test suite, not on screen; the only failing test, scratch_measure, needs the disc mounted.
<!-- SECTION:FINAL_SUMMARY:END -->
