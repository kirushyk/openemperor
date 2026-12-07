---
id: TASK-299
title: >-
  Halo's guard shield, height advantage mark and group number as GAME.EXE draws
  them
status: To Do
assignee: []
created_date: '2026-12-07T10:50:00Z'
labels: []
dependencies: []
ordinal: 495000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from TASK-165. GAME.EXE's halo also shows: the guard mode's !guard picture as a sprite like the chevrons (0x4c713c: 0x4c7aa0 with GuardShieldSize, size 1.5) while a unit guards (virtual 0x11c); the height/infantry-rock advantage mark !height (halo +0x14, 0x4c7548..0x4c7643, chosen by 0x138/0x144, placed by 0x485070); the group number as text of GroupTextSize at the unit's screen point (0x4c73cd..0x4c74d1, via the text manager at 0x809510); a refinery's spice ring (Spice empty/full, virtual 0x178/0x15c for buildings). The disc's script names them all (health\\script.txt).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A guarding unit shows the disc's guard picture over it as GAME.EXE does
- [ ] #2 A unit with a height advantage shows the disc's mark
- [ ] #3 Group numbers are drawn at the size GroupTextSize gives
<!-- AC:END -->
