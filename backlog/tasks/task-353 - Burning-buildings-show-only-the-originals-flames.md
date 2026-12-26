---
id: TASK-353
title: Burning buildings show only the original's flames
status: In Progress
assignee: []
created_date: '2026-12-22T19:36:00Z'
updated_date: '2026-12-22T20:45:00Z'
labels: []
dependencies: []
ordinal: 551000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Some buildings still burn with our own flames; use only the original's effects.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 It is as GAME.EXE does it, by its rules, data and disassembly
- [ ] #2 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Buildings and towers: done. They no longer get our flames (render::burns_with_flames); their badly damaged _h2 models give off their own !fire particles, which already play. Vehicles and wrecks still get our flames. The original shows each vehicle's rules DamageEffect (Small/Medium/LargeDamageFX -> ArtIni -> explosion\sfx_fire_2/1/0.xbf): particles only (!%01fire, !%Bru, !@%Bru) from its #SFXBox01, started at frame 0. To do: a particle giver that follows a damaged unit, and GAME.EXE's health threshold for starting it (the DamageEffect key is in the rules key table at 0x6494ac).
<!-- SECTION:NOTES:END -->
