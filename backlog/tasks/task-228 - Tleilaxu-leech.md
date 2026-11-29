---
id: TASK-228
title: Tleilaxu leech
status: Done
assignee: []
created_date: '2026-11-29T18:30:00Z'
updated_date: '2026-11-29T21:01:00Z'
labels: []
dependencies: []
ordinal: 424000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TLLeech from Rules.txt and GAME.EXE: made at an upgraded flesh vat; its Leech_B infests a vehicle, drains it and spawns a leech when it dies
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The upgraded flesh vat makes the leech
- [x] #2 Its shot infests a vehicle as GAME.EXE has it, draining it, and a destroyed infested vehicle brings a new leech
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::TlLeech replaces the extra: upgraded flesh vat, 1000, Light, speed 14, turn 0.3, 800, 15 s, CanSelfRepair, its levels. WeaponKind::Leech lobs Leech_B (7 tiles, ReloadCount 30); land_leech puts a Leech on an enemy vehicle that can be leeched (not TLLeech, HKBuzzsaw, aircraft, replicas, one already infested) and otherwise hurts by its Damage 100. feed_leeches drains 2 an update (its ShieldHealth); drained, the host dies and hatch_leeches brings out a TLLeech of the leech's side where it stood. Fire from the host's own side wears the leech's 200 (its Health) down.
<!-- SECTION:FINAL_SUMMARY:END -->
