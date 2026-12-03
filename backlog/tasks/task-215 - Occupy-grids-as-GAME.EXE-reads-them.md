---
id: TASK-215
title: Occupy grids as GAME.EXE reads them
status: To Do
assignee: []
created_date: '2026-11-27T19:45:00Z'
updated_date: '2026-12-03T23:53:00Z'
labels: []
dependencies: []
ordinal: 410000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Find how GAME.EXE parses each building's Occupy rows (s, d, p, b, n) and uses them for placement and movement, the refinery in particular. Occupy is rules keyword 154 (record 0x215fec). The switch at 0x527040 (keyword-47, 265 cases, table 0x528ea4) is not the buildings' one: its case for 154 reads a flag into +0x389. No code compares a byte with s, so the letters are likely mapped through a table.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 What each Occupy letter means to the original is found and written in docs/game-exe.md
- [ ] #2 Our buildings keep ground off and leave room as the original does, or what differs is logged
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Found the Occupy letter parse: GAME.EXE file 0x1277b4-0x1279bf, switch at 0x1277ff (table 0x1292c8 via bytes 0x1292e0). Four bit planes in a 0x148-byte block: building (b,d,p), crossable (n,d,s,p), kept clear (s), pad (p). Documented in docs/game-exe.md. Still to trace: where placement and movement read the planes. Ours now keeps other buildings off the s rows in front of a plot (cell_is_free) and the refineries' Occupy has its three s rows again.

Placement traced (TASK-268): 0x595f60 checks b, d, p and s squares and skips n; getters 0x525d30-0x525dc0. Movement's use of the planes (0x485bxx, 0x434xxx) still to trace.
<!-- SECTION:NOTES:END -->
