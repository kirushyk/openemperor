---
id: TASK-331
title: Zooming tilts the camera as GAME.EXE's does
status: Done
assignee: []
created_date: '2026-12-20T12:05:00Z'
updated_date: '2026-12-20T12:11:00Z'
labels: []
dependencies: []
ordinal: 529000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: since the switch to the original's zoom, zooming keeps the same angle to the horizon. Re-check the rules and GAME.EXE for how zoom changes the camera's pitch.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Zoom changes the view's pitch as GAME.EXE does
- [x] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
CAMERA.INI: DefaultTilt 50, MinTilt 30, MaxTilt 70, read at 0x5328e5.. into the camera's +0x28, +0x3c, +0x38 (radians), and 1/MinZoom, 1/MaxZoom into +0x30, +0x34. 0x5324f0 sets the distance factor z (+0x100, clamped to 0.8..2) and the tilt (+0x108): below 1, MinTilt + (Default - MinTilt)(z - 0.8)/(1 - 0.8); from 1, Default + (MaxTilt - Default)(z - 1)/(2 - 1). The opening (0x531f6a) tilts Default + (90 deg - Default)(z - 1)/(1/StartZoom - 1). 0x53221f builds the view from +0x108 less the inertia tilt (InertiaAngle 0).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The camera now tilts with the zoom as GAME.EXE's does: 30 deg fully in, 50 deg at the usual zoom, 70 deg fully out, linear in the distance on each side; a battle opens looking straight down and comes to the usual tilt as it zooms in. Camera::tilt in battlefield.rs; test the_camera_tilts_with_the_zoom_as_the_originals_does.
<!-- SECTION:FINAL_SUMMARY:END -->
