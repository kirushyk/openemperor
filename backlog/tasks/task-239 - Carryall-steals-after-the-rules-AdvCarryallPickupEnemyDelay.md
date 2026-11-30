---
id: TASK-239
title: Carryall steals after the rules' AdvCarryallPickupEnemyDelay
status: Done
assignee: []
created_date: '2026-11-30T21:26:00Z'
updated_date: '2026-11-30T21:27:00Z'
labels: []
dependencies: []
ordinal: 435000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE (0x442ddb) holds an advanced carryall over an enemy vehicle for AdvCarryallPickupEnemyDelay (60) updates before it lifts it; ours struggled 4 s.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An enemy vehicle is lifted 60 updates after the carryall takes hold
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
STRUGGLE_SECONDS is the rules' AdvCarryallPickupEnemyDelay, 60 updates (2.4 s), as 0x442ddb counts it over the enemy; it was 4 s.
<!-- SECTION:FINAL_SUMMARY:END -->
