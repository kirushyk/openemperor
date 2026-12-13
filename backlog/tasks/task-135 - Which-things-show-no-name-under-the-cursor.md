---
id: TASK-135
title: Which things show no name under the cursor
status: In Progress
assignee: []
created_date: '2026-11-22T01:16:00Z'
updated_date: '2026-12-13T03:40:00Z'
labels: []
dependencies: []
ordinal: 135000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Hanged figures and factory frigates show no tooltip when hovered. Check the rules for what says so and where else it applies, and follow it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The rules' flag for what shows no name is found and named
- [ ] #2 Everything it marks shows no tooltip, and everything else does
- [ ] #3 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
No rules key found. Names: gallows and house frigates are only in Text strings.txt (as are all units); E_Output_Text_Pickup.txt names barrels, trees, wrecks, the spotlight, the stunt frigate, Kynes's station. All have SLCT boxes. Ours: everything under the cursor shows its name. Asked the user which things show no name.

GAME.EXE (file offsets; +0x400000 for the address; map in docs/game-exe.md): see TASK-168: Tooltips\%s.ini (0x1f692c, at 0xb7614), ObjectTips (0x1f6b70), TerrainTips (0x1f6c9c, at 0xc0237).

2026-12-13, from disassembling GAME.EXE: no flag. The tip (0x4bd640) is the kind's ObjectTips entry in the disc's string tables, and a kind without one shows nothing. Gallows and the factory frigates do have entries ('Gallows', 'Atreides Frigate'), and nothing found in the picking leaves them out, against what the user remembers. Only 12 kinds have no entry: GPSFXLavasmoke(NL), GPSFXGreensmoke(NL), INGUCyclopseHouse, CubScout, INYakHauder, GUWormCatcher, FakeHarvester, SmallWorm, SurfaceWorm, BigWorm. Ours calls the gallows 'Hanged Figure'. Waiting on the user: follow the exe, or the memory. Details in docs/game-exe.md.
<!-- SECTION:NOTES:END -->
