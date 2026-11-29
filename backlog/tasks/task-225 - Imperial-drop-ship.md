---
id: TASK-225
title: Imperial drop ship
status: To Do
assignee: []
created_date: '2026-11-29T18:30:00Z'
updated_date: '2026-11-29T22:56:00Z'
labels: []
dependencies: []
ordinal: 421000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
IMDropShip: how GAME.EXE calls it in and what it brings
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The drop ship comes as GAME.EXE brings it
- [ ] #2 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Looked for what brings it (2026-11-29): GAME.EXE has no string naming IMDropShip; no mission script (detok of every .tok) names it; no map's objects hold it. The rules give it Carryall = TRUE, House = Imperial, Selectable = FALSE, AiUncontrolled; GeneralSFX.txt has DropShipTakeOff and DropShipLand 'called by the Drop Ship vehicle (incidental units which appear in one or two missions)'. Likely GAME.EXE picks a house's carrier by its Carryall flag and House, so the Imperial side's deliveries or reinforcements come by it: to do with TASK-173 (reinforcements) and TASK-144.1 (CarryAllDelivery).
<!-- SECTION:NOTES:END -->
