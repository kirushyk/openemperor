---
id: TASK-302
title: Menu scenes' parts move with the animated parts they sit in
status: In Progress
assignee: []
created_date: '2026-12-07T11:28:00Z'
updated_date: '2026-12-20T15:37:00Z'
labels: []
dependencies: []
ordinal: 498000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE poses a scene's parts within their parents, so what sits in an animated part moves, turns and opens with it. Our reader does so only for scenes laid flat (the progress popup, TASK-300); the others still place such parts by their own transform. Parts sitting in animated ones: options.xbf 180 (the Network/Sneak/Graphics edges), credits.xbf 181 (the astros in planet^), HouseSelect.xbf 47 (nebulas in the logo lines, Heighliner engines/lights), skirmish.xbf 154 (in MainBkg), loadsave.xbf 18 (LoadBox's edge, slider and arrows, now shrunk to nothing), briefing.xbf 27, campaign.xbf 168 (E/Fselect in F), newunit.xbf 1. Our own controls drawn over these scenes may need to give way to the scene's.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every menu scene poses parts within the animated parts they sit in
- [ ] #2 Each affected screen is checked in the game against the original
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Every scene now gathers its parts within the animated parts they sit in (frontend.rs build: gather(.., Some(None), ..) for all, not only flat scenes). Tests pass; the main menu looks unchanged. Screens left to check in the game: options, credits, house select, skirmish, load/save, briefing, campaign map, new units.
<!-- SECTION:NOTES:END -->
