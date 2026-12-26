---
id: TASK-343
title: The build bar's tab follows what there is to build
status: In Progress
assignee: []
created_date: '2026-12-21T11:07:00Z'
updated_date: '2026-12-21T11:23:00Z'
labels: []
dependencies: []
ordinal: 541000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: if only one construction tab gained something to select and the others are empty, switch to it immediately and automatically. Something ready to place gives the buildings tab an extra glow: copy its animation from GAME.EXE. The selected tab's icon rotates: re-implement it as GAME.EXE does.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 When only one tab has anything to build, it is selected at once, as GAME.EXE does
- [ ] #2 A building ready to place makes its tab glow as GAME.EXE animates it
- [x] #3 The selected tab's icon turns as GAME.EXE turns it
- [x] #4 Tests cover each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE's build tabs are SIDEBAR.TXT's Icons (Mesh, SelectMesh, FlareMesh, GlowMesh, AnimMesh, Event Enable/Disable). Its Icon keeps them at +0x104/+0x108 flare/+0x10c glow/+0x110 back/+0x114 anim/+0x118 select. SetEnabled (0x4d0ae0) shows the tab and its GlowMesh together, shows SelectMesh while selected, and plays the sidebar model's Enable/Disable event (Infantry 53/46, Vehicles 54/47, Buildings 55/48, Starport 56/49, Upgrade 57/50). FlareMesh is the hover light (0x4d0ee0). 0x4d0fc0 holds an unselected tab's AnimMesh at frame 0, so only the selected symbol turns: done (Game::tab_turned). The glow meshes in SIDEBAR1.XBF have no animation of their own (4 still faces each). What GAME.EXE adds when something is ready would be the Enable event's animation, and our XBF reader reads no events for the sidebar (no sequences). Open: whether the glow should follow enabled (GAME.EXE) or ready (ours now); needs the user's look. Auto switch: Game::follow_build_tabs.
<!-- SECTION:NOTES:END -->
