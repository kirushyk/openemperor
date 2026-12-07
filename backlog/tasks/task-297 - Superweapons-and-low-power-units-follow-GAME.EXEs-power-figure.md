---
id: TASK-297
title: Superweapons and low-power units follow GAME.EXE's power figure
status: To Do
assignee: []
created_date: '2026-12-07T09:52:00Z'
labels: []
dependencies: []
ordinal: 493000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Findings from GAME.EXE (addresses in memory; file offset = address - 0x400000):

- Power figure (0x53ee90): f = 100 - 50 x used / made (used at side+0x870, made at side+0x86c), clamped to 0..100; 0 when nothing is made and nothing used. Used = made gives 50; used > made gives below 50.
- Power level (0x53ede0), from the same figure: 0 when f <= 0 (or nothing made and used), 1 when 0 < f < 50, 2 when 50 <= f <= 60, 3 when f > 60 (constants 0x5c4560 = 0, 0x5c92e4 = 50, 0x5c92e8 = 60).
- Superweapon charge (0x53d22e): the palace's weapon charges only while f is above 0 and at least 50; otherwise the charge does not advance. We charge it regardless of power.
- DisableWithLowPower (0x4879e0): a unit whose rules record has the flag (record+0x3d1) works only while its side's level is 2 or more (f >= 50). This matches our is_short_of_power (used > made) except for a side that makes and uses nothing (level 0).
- The power gauge (0x4cfbf0) keeps the level; dropping below 2 plays PowerDown, rising to 2 or more plays PowerUp (0x5f7744 / 0x5f773c). Its needle picks one of 16 meshes by f / 100 against steps of 0.0625.
- Not found yet: whether low power slows building (our LOW_POWER_PACE 0.5 is still a guess; see TASK-28).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A palace's superweapon charges only while its side's power figure is above 0 and at least 50, as 0x53d22e
- [ ] #2 DisableWithLowPower units stop at GAME.EXE's level below 2, including a side making no power
- [ ] #3 PowerDown and PowerUp play when the player's level crosses 2, if not already
<!-- AC:END -->
