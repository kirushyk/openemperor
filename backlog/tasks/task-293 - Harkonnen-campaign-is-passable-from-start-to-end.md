---
id: TASK-293
title: Harkonnen campaign is passable from start to end
status: Done
assignee: []
created_date: '2026-12-06T23:33:00Z'
updated_date: '2026-12-07T00:00:00Z'
labels: []
dependencies: []
ordinal: 489000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Every Harkonnen battle on the disc can be won and the campaign goes through to its end, as was done for the Atreides.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 --try-missions harkonnen reports every Harkonnen battle won
- [x] #2 The Harkonnen campaign plays through from its first battle to its end, civil war sides included
- [x] #3 Tests cover the run through
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Disc mounted from ~/dune.iso. Before: 50 of 51 Harkonnen battles won; 'Ordos homeworld assault' lost by itself in 20 s, the player's army put by the script at GetSidePosition(player), which was the map's Default point, inside the Ordos base on Draconis IV. GAME.EXE starts the human's side at an entrance (0x4b616b), the first in a battle with no territory to come from.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
fight() starts the player at the map's first entrance in every scripted battle past the territories (game::player_start), as GAME.EXE does; --try-missions harkonnen: 51/51 won (Atreides 53/53 still). New --try-campaign <HOUSE> plays a campaign through on the disc headlessly: Harkonnen won after 30 battles with Copec and with Gunseng in the civil war. Tests: campaign won_through for both civil-war sides, game player_start, CLI parse.
<!-- SECTION:FINAL_SUMMARY:END -->
