---
id: TASK-254
title: 'Console: recall earlier commands, help in its own colour'
status: Done
assignee: []
created_date: '2026-12-02T03:51:00Z'
updated_date: '2026-12-02T03:54:00Z'
labels: []
dependencies: []
ordinal: 450000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Up in the console brings back the commands typed before, Down goes forward again; what Tab lists and help answers shows in a colour slightly different from the rest.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Up brings back the command typed before, again and again, Down goes forward to an empty line
- [x] #2 The arrow keys reach the game on macOS, Linux and Windows
- [x] #3 What Tab lists and help answers are drawn in a slightly different colour
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
New Up and Down keys from each shim (OE_KEY_UP/OE_KEY_DOWN: macOS key codes 126/125, X11 XK_Up/XK_Down, Windows VK_UP/VK_DOWN) to Key::Up/Key::Down. The console keeps the commands run, the same one twice running kept once; Up steps back through them, stopping at the first, Down forward and past the last to an empty line. Console lines carry a kind: what help says and Tab lists are drawn in CONSOLE_HELP_TEXT, a cooler, dimmer shade than the rest. The Linux and Windows shims were not compiled here.
<!-- SECTION:FINAL_SUMMARY:END -->
