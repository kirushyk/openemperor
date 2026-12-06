---
id: TASK-277
title: Bases left on a territory carry over into its next battle
status: Done
assignee: []
created_date: '2026-12-06T04:39:00Z'
updated_date: '2026-12-06T04:54:00Z'
labels: []
dependencies: []
ordinal: 473000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE keeps the buildings standing on a territory's map after its battle and gives them back to the side defending it the next time it is fought over ('Map has been played on, but no carryover buildings for defending side %d', 0x5f6668, at 0x4b6202; the defender's list of carried-over objects +0x68/+0x6c places its start at the nearest base point, 0x4b5fee). Ours starts every territory battle from the map and script alone.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 After a territory battle, the buildings standing there are kept with the campaign, by territory and owner
- [x] #2 The next battle on that territory puts the holder's kept buildings back where they stood, built
- [x] #3 Kept bases are saved with the campaign
- [x] #4 Tests cover keeping, restoring and saving
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
As a campaign battle for a territory ends, Game::standing_buildings (every house's buildings and towers still alive) replaces what Campaign keeps for that territory (Campaign::keep, saved with the campaign). The next battle there gives the enemy's side its house's kept buildings back where they stood, with their health (Game::put_back_kept), and starts that side at the base point nearest the first of them (Terrain::computer_start). As in GAME.EXE (0x4924c0), the player's side gets none of its own back. Ours puts them back after the script's first run and skips any whose squares are already taken, so they never stand on a base the map or the script puts down; GAME.EXE places them before the script. Tests in campaign.rs and game.rs.
<!-- SECTION:FINAL_SUMMARY:END -->
