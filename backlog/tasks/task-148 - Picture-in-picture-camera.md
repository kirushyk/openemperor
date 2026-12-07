---
id: TASK-148
title: Picture-in-picture camera
status: Done
assignee: []
created_date: '2026-11-23T14:32:00Z'
updated_date: '2026-12-07T03:24:00Z'
labels: []
dependencies: []
ordinal: 148000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original shows a second, small view for the scripts: PIPCameraLookAtPoint F114 (108 uses; case file 0xf3760, 0x4d), PIPCameraPanToPoint F115, PIPCameraZoomTo F117 (0xf383d), PIPCameraStartRotate/StopRotate F119/F120 (0xf389b, 0xf38ca), PIPCameraTrackObject F121 (435 uses in 136 scripts; 0xf38ef, 0x2d), PIPCameraStore/Restore F126/F127 and PIPRelease F128 (466 uses; 0xf3a23, 0x38). We send F114 and F115 to the main camera and drop the rest. The window's place and frame are in the in-game interface scripts (UI data). Offsets are into GAME.EXE as Game1.cab holds it (2 449 408 bytes); add 0x400000 for the address in memory. The map is docs/game-exe.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A script's PIP calls open a small view showing what they point it at, and PIPRelease closes it
- [x] #2 The main camera is left alone by them
- [x] #3 Its place and size are the original's
- [x] #4 It is tinted green, framed with the disc's reticule_64.tga added over it, and outlined on the radar
- [x] #5 It plays GreenTVScreenOn as it opens and GreenTVScreenOff as it closes, 125 updates after PIPRelease
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The scripts' PIP functions (F114-F127, the main camera's + 14) now drive a camera of their own; PIPRelease closes the view 125 updates later (0x514c30). It opens as the main camera looks, zoomed to 0.6 (0x5785c0, 0x5324f0), in the box 0x5148e0 works out: x = W*404/800, y = 3, w = W*176/800 and h = H*132/600, each rounded up to a multiple of 4. The Metal shim draws its world (with its own shadows; water without a mirror) into that box with a depth of its own, multiplied by 0x8070ff70's (0x70, 0xff, 0x70) as GAME.EXE does. Over it, reticule_64.tga is added, and the radar outlines what it sees in green. GreenTVScreenOn/Off play as it opens and closes. The main camera stays the player's. Tests: game opens/keeps/closes, hud box; Atreides --try-campaign still won.
<!-- SECTION:FINAL_SUMMARY:END -->
