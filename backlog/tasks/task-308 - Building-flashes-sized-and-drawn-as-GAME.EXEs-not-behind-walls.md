---
id: TASK-308
title: Building flashes sized and drawn as GAME.EXE's, not behind walls
status: In Progress
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-07T15:24:00Z'
labels: []
dependencies: []
ordinal: 504000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the flash on the Atreides barracks is too big and drawn behind the walls; check other buildings' flashes that go behind walls.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Building flashes are GAME.EXE's size
- [ ] #2 They are drawn over what is in front of them as in GAME.EXE, not hidden by walls
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Findings (2026-12-07): the barracks' lights are the models' particle systems, not our glints. Atreides: =!%GFlash size 16, two at once, on #light01-04/07/08 (stay on the part); !%RFlash size 8 on #light05/06/09/10, which the animation slides along (05/06 at y 61.7 diagonally inwards, 09/10 from the front edge at y 2 back to z -56 at y 9.5). Harkonnen: GFlash 12, fire 46, smoke 32. Ordos: Landlight 4, GFlash 12. No pile-up: a stay-on system bursts once (wait -1). We draw a particle +-size/2 (GAME.EXE stores half its size on the point, 0x4b30ff), pulled towards the camera by that half and depth-tested. Not yet found: GAME.EXE's draw of the particle point lists (added to the scene with 0x418670 at slot 0; buffers 24-byte points at list+0x14, 16-byte transformed at +0x18, made by 0x406180 only for particles). That code decides the on-screen size of 'half' and whether depth hides them; 0x41dfc5 is the mesh transformer, not it.
<!-- SECTION:NOTES:END -->
