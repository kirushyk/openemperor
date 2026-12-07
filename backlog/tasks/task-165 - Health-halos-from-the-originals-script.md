---
id: TASK-165
title: Health halos from the original's script
status: Done
assignee: []
created_date: '2026-11-23T14:33:00Z'
updated_date: '2026-12-07T10:50:00Z'
labels: []
dependencies: []
ordinal: 165000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Halos and bars are laid out by health\script.txt (file 0x202ff0, read at 0xf8ac9; parser messages 0x1f70b8 at 0xc8831): GuardShieldSize, GroupTextSize, HaloSpeed (0x1f70e0-0x1f7100), with pictures %s\health\%s.tga and %s%d.tga for Health, Veteran, Shield, Carry and Advantage (0x1f7140-0x1f7198). Offsets are into GAME.EXE as Game1.cab holds it (2 449 408 bytes); add 0x400000 for the address in memory. The map is docs/game-exe.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Veteran units show the disc's !veteran chevrons above them, as GAME.EXE's 0x4c7aa0 hangs them
- [x] #2 Shielded, carrying and loaded units show their shield and load rings, wiped round to what they hold
- [x] #3 Selected things lie in the disc's halo: its turning ring, the health's ring wiped round to what is left, and shield and carry rings likewise
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The disc's health\script.txt is read (HaloSpeed -0.005, GuardShieldSize 50, Halo, Health 0-6, Veteran 0-2, Carry/Spice/Shield empty and full) and its pictures given to the backend. A selected thing lies in GAME.EXE's halo (0x4c6de0, 0x4c7220, 0x514c70, 0x5151d0): flat pictures a little over its model's lowest point, as far across as its model's first frame reaches, turning with it and added to the ground: the dotted ring turning by HaloSpeed each update, over it the health ring of the picture for what is left (floor of 7 x share, at most the last) wiped round from the model's +z edge towards +x to that share; a harvester's load or an APC's seats as Carry, a shield as Shield, each full over empty. Its health bar is left out while the halo shows. A veteran's chevrons are the disc's !veteran picture for its rank, added, a square of GuardShieldSize over a machine (a third over a soldier or building) hung from 1.5 times that over it (0x4c7aa0), selected or not. Tests: the wipe; the halo and a model's reach read off the disc. Left for TASK-299: the guard picture, the height-advantage mark, group-number size, a refinery's spice.
<!-- SECTION:FINAL_SUMMARY:END -->
