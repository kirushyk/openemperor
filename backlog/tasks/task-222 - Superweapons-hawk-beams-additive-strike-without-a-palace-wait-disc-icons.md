---
id: TASK-222
title: 'Superweapons: hawk beams additive, strike without a palace wait, disc icons'
status: Done
assignee: []
created_date: '2026-11-29T04:03:00Z'
updated_date: '2026-11-29T04:23:00Z'
labels: []
dependencies: []
ordinal: 418000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Hawk Strike's vertically stretched beams (eaglebeam.tga, alpha 0) are missing and its hawk too opaque: GAME.EXE draws effect pictures without '@' added whole (D3D ONE/ONE, flag 0x200). All three strike only after a silent palace-opening wait the rules do not have. The superweapon cell shows a drawn symbol instead of ArtIni's icons.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The ? parts of effect models painted with unmarked pictures are added whole, ignoring alpha, as GAME.EXE's 0x200 textures
- [x] #2 The Death Hand, Hawk Strike and Chaos Lightning leave their palace as soon as fired
- [x] #3 The superweapon cell shows ArtIni's HK_DeathHand, AT_Hawk and OR_Chaos icons, grey while charging
- [x] #4 Tests pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Effect parts set off by their animation (? or cued) with pictures not marked @ are added whole (Shows::Added, shader level -2, alpha ignored), as GAME.EXE's 0x200 textures (0x41c931, 0x4b3320, 0x4b34c0, blend switch 0x40ee9d): the Hawk Strike's 1300-tall eaglebeam beams and eaglewing hawk, the Atreides palace beam and the hawk marks now show, and no solid copy of them. The palace-opening wait (opens_seconds) is gone: superweapons leave and play their palace sight the moment they are fired. The superweapon cell shows ArtIni's HK_DeathHand / AT_Hawk / OR_Chaos icons, grey while charging, green while aiming. Disc tests added; full suite passes but for the pre-existing faction_screen_and_message_box_fit.
<!-- SECTION:FINAL_SUMMARY:END -->
