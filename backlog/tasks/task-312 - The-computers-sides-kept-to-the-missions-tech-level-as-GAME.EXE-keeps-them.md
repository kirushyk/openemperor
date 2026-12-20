---
id: TASK-312
title: The computer's sides kept to the mission's tech level, as GAME.EXE keeps them
status: Done
assignee: []
created_date: '2026-12-07T15:53:00Z'
updated_date: '2026-12-20T15:33:00Z'
labels: []
dependencies: []
ordinal: 508000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the player cannot have extra refinery pads in the first missions, but the enemy can; maybe the enemy has a tech level too, which would also stop the first Harkonnen mission's Hawk Strike. Check GAME.EXE.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 What GAME.EXE limits a computer side by (tech level or otherwise) is found and noted
- [x] #2 Our computer sides build, upgrade and use special weapons within the same limits
- [x] #3 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE: each side has its own tech level (side record +0x14, read by 0x46ca80); its AI reads it in ~20 places and is tuned per tech level by AI0001's ai.ini (FirstTechLevelToBuildTurrets=3, FirstTechLevelForReactive=4, MaxTurretsAtLowTech, FirstCampaignGameTechLevel=2) and ai_difficulty.ini ([Tech1]..[Tech8]: MaxAiUnits, NumBuildings, BuildingDelay, UnitDelay, MaxTurretsAllowed=0 at 1-2...). The AI always creates its special-weapon tactic (0x43eca0 makes kind 2 unconditionally, 0x43ff10), so the Hawk Strike gate is in the weapon getting ready, not in tech. Not found yet: what sets a side's +0x14 in a campaign battle, and the shared production check against it. Done: our computer sides now build, train and upgrade only what the battle's tech level (Game::tech) has brought, as the player does; ai_difficulty.ini's per-tech limits are not used yet.

Where a side's tech level (+0x14) comes from: 0x47e8b0 makes a side for each game-setup player entry (0x7c86dc, 0x98 bytes each, got by 0x534f50) through 0x594150 -> 0x53b1b0, whose 4th argument, the entry's +0x54, becomes the side's +0x14. New entries start at -1 (0x5349cd). The only setter, 0x5359a0(tech), gives every entry the same tech (callers: the network message at 0x47c4d2/0x47d2d5, the skirmish setup's 7-or-8 choice at 0x58411f, a reset to 1 at 0x4e568f); the skirmish setup's default is 8 (0x536690, 0x536a5b). Sides a script makes are given 9 (0x4f117a, 0x5979d0). So all players share one tech level, as our Game::tech does for every side. Not pinned down: which code writes it for a campaign mission (CCampaignManager::CreateGame 0x490f30 does not call 0x5359a0).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Computer sides build, train and upgrade only what the battle's tech level has brought, as the player does. GAME.EXE limits each side by its own tech level, made from the game setup's player entry, which its only setter gives every player alike, so one shared tech level matches it. Notes give the addresses; ai_difficulty.ini's per-tech limits are left for the AI tasks.
<!-- SECTION:FINAL_SUMMARY:END -->
