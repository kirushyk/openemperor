---
id: TASK-379
title: Read the figures of the rules our own guesses stand in for
status: To Do
assignee: []
created_date: '2026-12-26T22:51:00Z'
updated_date: '2026-12-27T09:55:00Z'
labels: []
dependencies: []
ordinal: 577000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rules.txt gives figures for things the game still does by its own guess, since they were never copied from it: a harvester's UnloadRate (ours: 30 s a load), StealthDelayAfterFiring (ours: seen for 4 s), the sand storms' StormMinWait to StormMinLife and StormKillChance, SuppressionDelay and SuppressionProb, InfDamageRangeBonus, HitSlowDownAmount and Duration, FogRegrowRate, SpiceMound. Find how GAME.EXE uses each, then read it from the file.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each listed figure is read from Rules.txt or its absence explained
- [ ] #2 How GAME.EXE uses each is written in docs/game-exe.md
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
HitSlowDownAmount and Duration are read since TASK-380.

StealthDelayAfterFiring, SuppressionDelay and SuppressionProb are read and used as of TASK-381.
<!-- SECTION:NOTES:END -->
