---
id: TASK-298
title: >-
  Scripts' buildings stand round their point: Alazor Steppe's lightning gate and
  hall in their walls' gaps
status: Done
assignee: []
created_date: '2026-12-07T10:35:00Z'
updated_date: '2026-12-07T10:43:00Z'
labels: []
dependencies: []
ordinal: 494000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In Attack Alazor Steppe (ATP1M6FR) the lightning gate (HLINLighGate, 5x1) and the hall (HKINTrafford, 5x4) stood two squares off the gaps their walls leave. The script puts walls from -6 to -3 and 3 to 6 and the gate at 0; we laid a script's building from its point across and down, as a map's. GAME.EXE's NewObjectOffsetOrientation (case 0xf3cc9) adds the offsets at 32 a square, snaps the point to its square's middle (0x4e5d60, 0x4e5e70) and makes the thing there (0x5953e0); the scripts' camps are laid symmetric round their buildings' points (ATP1M7FR: walls -8..8, outpost and refinery at 0, windtraps at +-4), so a script's building stands round its point. Map objects keep the corner rule the Heighliner's frigates need.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A building a script puts down stands with its middle square on the point
- [x] #2 Alazor Steppe's gate and hall stand in their walls' gaps
- [x] #3 Map objects still stand from their point across and down
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A building a script puts down (NewObjectOffsetOrientation, facing given, not a dug-in yard) now stands with its middle square on the point (Anchor::Middle; the one past the middle for an even size), as GAME.EXE's case 0xf3cc9 makes it at its square's middle and the scripts lay their camps out round their buildings' points. Alazor Steppe's 5x1 lightning gate and 5x4 hall stand in the gaps their walls leave. A map's objects keep the corner rule (Heighliner frigates). Test: gate and hall placed round their point. --try-missions: Atreides 53, Harkonnen 51, Ordos 52 battles, all won.
<!-- SECTION:FINAL_SUMMARY:END -->
