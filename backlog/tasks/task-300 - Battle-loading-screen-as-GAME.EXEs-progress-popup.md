---
id: TASK-300
title: Battle loading screen as GAME.EXE's progress popup
status: Done
assignee: []
created_date: '2026-12-07T11:18:00Z'
updated_date: '2026-12-07T11:32:00Z'
labels:
  - ui
dependencies: []
ordinal: 496000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE loads a battle under its ProgressBar popup (progressbar.txt, frontend\progress.xbf): it opens over frames 0-7 at 50 ms a frame, sets frame 10 + 100 x share as the loader reports 1, 2, 3, 4, 84, 88-95 and 100 (0x47e490, 0x4b7986), each report adding its line to MessageListBox (FlavourText Flavour1-6, '.', LoadLoadOk 'Concluded'), and closes over frames 110-117. The title LoadingTitle reads WolLobby HandshakeLoad 'Loading game…'. The popup is laid flat on the screen by its #screen marker, its insides moving with its animated backdrop.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The loading screen draws progress.xbf's scene, flat, with its insides opening and closing with its backdrop
- [x] #2 The popup's frame follows GAME.EXE: frames 0-7 opening, 10 + the reported share while loading, 110-117 closing
- [x] #3 Its list shows the loader's lines as GAME.EXE reports them, and its title 'Loading game…'
- [x] #4 Without the disc, the screen still shows the title, the lines and a bar
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Screen::Loading now draws GAME.EXE's ProgressBar popup, frontend\progress.xbf, laid flat on the screen by its #screen (806x619 units, y up), its insides posed within its animated black backdrop so they open out across with it. Its frame follows GAME.EXE: 0-7 opening at 50 ms a frame, then 10 + the last reported share as the loader's reports (1, 2, 3, 4, 84, 88-95, 100) come over the time left, then 110-117 closing; LOADING_SECONDS is still 2. The list (#text) shows each report's line, FlavourText and its dots ending 'Concluded'; the title (#text02) reads HandshakeLoad 'Loading game…'. Without the disc a bar stands where the popup's runs. Nesting is limited to flat scenes for now (TASK-302); the briefing box is TASK-303.
<!-- SECTION:FINAL_SUMMARY:END -->
