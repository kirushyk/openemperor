---
id: TASK-338
title: Whether the tech level limits superweapons
status: Done
assignee: []
created_date: '2026-12-20T21:55:00Z'
updated_date: '2026-12-20T22:11:00Z'
labels: []
dependencies: []
ordinal: 536000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Check GAME.EXE and the rules for whether an enemy's superweapon (Palace) is held back by the tech level, and match it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 What GAME.EXE and the rules say is written down
- [x] #2 Superweapons are limited as the original limits them
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Rules: the superweapons ([HKDeathHand], [ATHawkWeapon], [ORBeamWeapon]) have no TechLevel. Each needs only its PrimaryBuilding, the palace, which has TechLevel = 8. GAME.EXE's per-kind availability loop (0x53d16f..0x53d1bd) makes a kind available when the side's tech (+0x14) >= the kind's TechLevel (+0x84) and its prerequisites stand (0x53bb90). Kinds flagged at +0x3d3 also need a game-setup switch (0x8741c0, 0x4e8680), apparently the skirmish 'superweapons' option. It charges only while available and powered (0x53d22e). So the tech level holds a superweapon back only through the palace: below 8 no palace can be built, and a palace already on the map still charges. Our code already does this: palaces are built only at Game::tech >= 8 by player and AI, charge_superweapons needs only a palace and power, and superweapon_allowed has the skirmish switch. No change.
<!-- SECTION:FINAL_SUMMARY:END -->
