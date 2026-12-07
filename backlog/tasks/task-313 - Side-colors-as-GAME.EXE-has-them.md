---
id: TASK-313
title: Side colors as GAME.EXE has them
status: Done
assignee: []
created_date: '2026-12-07T15:54:00Z'
updated_date: '2026-12-07T16:14:00Z'
labels: []
dependencies: []
ordinal: 509000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: re-check the side colors against GAME.EXE.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each side's color is GAME.EXE's, found where GAME.EXE sets it
- [x] #2 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE reads the 16-entry side colour table (0x602d60, 12 bytes each) from MODEL0001's artini.txt 'Side (n); Recolor (r,g,b);' at 0x4b7495: 0 (0,133,226), 1 (175,36,22), 2 (146,253,202), 3 (255,121,25), 4 (64,255,0), 5 (127,72,189), 6 (255,240,106), 7 (255,163,224); 8-10 pure blue/red/green, 'alternate colours for Extra campaign player'. A side's colour index is at +0x81+side of the object 0x808d14 (set 0x481480, read 0x481520); new sides start at 6 (0x47df67). In a campaign (mode 0xcc8 2..3) each player's colour is by house in Rules' HouseTypes order (Atreides 0, Ordos 1, Harkonnen 2): Atreides 0, Harkonnen 1, Ordos 2, else 3 (0x490620 and five more sites). Recolouring (0x4fb520): a texture copy per (colour, texture) in which every pixel with R=G=0 and B>0 becomes B/256 x colour (888 surfaces; on 555 ones the 5-bit test).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Side colours are the disc's ArtIni Recolor values; Ordos fight in colour 2 (mint) in the campaign, not green; a model's house parts are its pixels with no red or green at all, as GAME.EXE recolours them.
<!-- SECTION:FINAL_SUMMARY:END -->
