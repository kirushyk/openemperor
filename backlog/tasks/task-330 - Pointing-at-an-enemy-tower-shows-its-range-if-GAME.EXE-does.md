---
id: TASK-330
title: Pointing at an enemy tower shows its range, if GAME.EXE does
status: Done
assignee: []
created_date: '2026-12-20T12:05:00Z'
updated_date: '2026-12-20T12:07:00Z'
labels: []
dependencies: []
ordinal: 528000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: check whether the original shows an enemy tower's range when the cursor is on it, and do it if so.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 GAME.EXE's behaviour is found and noted
- [x] #2 If it shows the range, ours does too, with a test
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE's hover handler 0x4bba30 (called after the cursor choice at 0x4bb9ec) highlights through 0x4fb750(object, show, range): the object under the cursor, if an enemy by 0x597750 (relation 1, the same test the cursor's attack choice uses at 0x4ba122), gets show=1, range=0 (0x4bbb83): no range ring, which 0x51e130 takes away. The player's own selected units get show=1, range=1 (0x4bbaff), added to the range renderer (0x51e080; object built at 0x51d590 with systemrange_32.tga, kept at +0x2b0). So an enemy tower pointed at shows no range; own selected towers do (their RangeIndicator/RangeMask in Rules.txt: HKFlameTurret 8, HKGunTurret 10, ATPillBox 9, ATRocketTurret 12, ORPopUpTurret 9), which is TASK-166 #3.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Checked: GAME.EXE shows no range for an enemy tower under the cursor, so nothing to add here. The range rings of the player's own selected towers stay with TASK-166 #3.
<!-- SECTION:FINAL_SUMMARY:END -->
