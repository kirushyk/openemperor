---
id: TASK-312
title: The computer's sides kept to the mission's tech level, as GAME.EXE keeps them
status: In Progress
assignee: []
created_date: '2026-12-07T15:53:00Z'
updated_date: '2026-12-07T15:59:00Z'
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
- [ ] #1 What GAME.EXE limits a computer side by (tech level or otherwise) is found and noted
- [x] #2 Our computer sides build, upgrade and use special weapons within the same limits
- [x] #3 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE: each side has its own tech level (side record +0x14, read by 0x46ca80); its AI reads it in ~20 places and is tuned per tech level by AI0001's ai.ini (FirstTechLevelToBuildTurrets=3, FirstTechLevelForReactive=4, MaxTurretsAtLowTech, FirstCampaignGameTechLevel=2) and ai_difficulty.ini ([Tech1]..[Tech8]: MaxAiUnits, NumBuildings, BuildingDelay, UnitDelay, MaxTurretsAllowed=0 at 1-2...). The AI always creates its special-weapon tactic (0x43eca0 makes kind 2 unconditionally, 0x43ff10), so the Hawk Strike gate is in the weapon getting ready, not in tech. Not found yet: what sets a side's +0x14 in a campaign battle, and the shared production check against it. Done: our computer sides now build, train and upgrade only what the battle's tech level (Game::tech) has brought, as the player does; ai_difficulty.ini's per-tech limits are not used yet.
<!-- SECTION:NOTES:END -->
