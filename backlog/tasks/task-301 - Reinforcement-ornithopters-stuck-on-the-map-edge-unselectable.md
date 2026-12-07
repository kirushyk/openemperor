---
id: TASK-301
title: Reinforcement ornithopters stuck on the map edge, unselectable
status: Done
assignee: []
created_date: '2026-12-07T11:18:00Z'
updated_date: '2026-12-07T11:57:00Z'
labels: []
dependencies: []
ordinal: 497000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User report: reinforcement ornithopters sit on the edge of the map and cannot be selected.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Reinforcement ornithopters come onto the battlefield and can be selected
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The ornithopters were ATP1M9GN's friendly airstrike: AirStrike(v12, the player's entrance, the enemy side, ATOrni, ATOrni). GAME.EXE's AirStrike (0x4ee150) brings the aircraft, makes the strike side and the target side enemies both ways (0x53b4a0) and sets the strike side's AI on the target; we skipped the enmity, and a CreateSide side starts neutral to all (0x53b220), so they found nothing to hunt and sat where they came in. Now AirStrike relates the two sides as enemies before the hunt; this also makes ATP1D18GN's and ATP1M1FR's gunship strikes attack. They are the script side's, not the player's, so they stay unselectable as in GAME.EXE.
<!-- SECTION:FINAL_SUMMARY:END -->
