---
id: TASK-247
title: 'Heighliner: the Mongooses are the player''s only when found'
status: Done
assignee: []
created_date: '2026-12-01T23:11:00Z'
updated_date: '2026-12-01T23:12:00Z'
labels: []
dependencies: []
ordinal: 443000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On the Atreides Heighliner the Mongooses were the player's at once: the map's Atreides frigates were given to the player by house, and one stood by the Mongooses, so SideNearToSide held at the start. GAME.EXE gives a map's objects the owner the map names (0x4e65c1).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A map's object is read with its owner: 0 the player's, 1 the first computer player's, 2 and 3 nobody's
- [x] #2 A scripted battle's map objects take that owner, not one by house; incidental ones stay nobody's
- [x] #3 On the Atreides Heighliner the Mongooses stay their side's until the player's units come near
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GAME.EXE's map loader (0x4e65c1) gives each map object the side its record names: 0 the player, 1 the first computer player (0x535fd0), 2 side 15 and 3 side 14, nobody's. We read those two bytes as MapOwner and place by it instead of by house, keeping incidental things nobody's. The Heighliner's Atreides frigates are nobody's now, so the one beside the Mongooses no longer makes SideNearToSide hold at the start; headless, the Mongooses stay their side's. Also, on the first territory's map a Harkonnen player no longer gets the Harkonnen base.
<!-- SECTION:FINAL_SUMMARY:END -->
