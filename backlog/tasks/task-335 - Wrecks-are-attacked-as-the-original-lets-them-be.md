---
id: TASK-335
title: Wrecks are attacked as the original lets them be
status: Done
assignee: []
created_date: '2026-12-20T21:55:00Z'
updated_date: '2026-12-29T13:01:00Z'
labels: []
dependencies: []
ordinal: 533000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The user recalls wrecks can be attacked without holding Control (force fire) in the original. Check GAME.EXE and the rules, and match it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 What GAME.EXE does with a click on a wreck is written down
- [x] #2 A wreck is attacked the way the original attacks it
- [x] #3 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE: a new side (0x53b1b0) starts with all 16 relations 2 (neutral), itself 0; only the players are made enemies of each other (0x47e8b0 -> 0x597970). Side 15, which holds the map's incidentals (wrecks, barrels), stays neutral to all. The cursor code 0x4ba100 gives the attack cursor without a modifier only when 0x597750 finds the target's side an enemy (relation 1); otherwise only with Control (0x812e1c). So a wreck is attacked only with Control in the original, as we already do (game.rs attackable_under_cursor). No change made; waiting on the user if they want plain-click attack anyway.

The user decided: wrecks are attacked with a plain click, a chosen difference from GAME.EXE. The wrecks are told by the rules: what is nobody's and leaves a crate (ObjectTypeWhenGone) once destroyed.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A plain click attacks what is nobody's and leaves a crate once destroyed by the rules (wrecked harvester, buggy, sandcrawler, medical vehicle and the two transports). GAME.EXE needs Control there; the user chose this. Barrels, trees and houses still need Control. Covered by what_is_nobodys_is_attacked_only_with_control_held_but_for_wrecks.
<!-- SECTION:FINAL_SUMMARY:END -->
